mod auth;
mod db;
mod github;

use chrono::Utc;
use code_museum_domain::{
    is_valid_github_owner, parse_github_url, validate_collection_name, validate_museum_description,
    validate_museum_name, validate_repo_relative_path, PedestalType, RoomKind, ThemePreset,
};
use code_museum_shared::{
    AddProjectToCollectionRequest, CreateCollectionRequest, HealthResponse, ImportProfileResponse,
    ImportProjectRequest, ImportProjectResponse, MuseumOverviewResponse, ProjectFilterQuery,
    RepoTreeResponse, UpdateCollectionRequest, UpdateExhibitRequest, UpdateMuseumRequest,
};
use worker::*;

use crate::auth::{is_admin_editing_enabled, json_error, require_admin_auth};
use crate::github::{
    fetch_public_profile_repos, fetch_public_repository, fetch_repo_file_content,
    fetch_repo_tree_and_commits, GithubFetchError,
};

const ALLOWED_ACCENTS: &[&str] = &["#C9A86A", "#568BFF", "#9567FF", "#65B891", "#DEA584"];

#[event(fetch)]
async fn fetch(req: Request, env: Env, _ctx: Context) -> Result<Response> {
    let url = req.url()?;
    let path = url.path();

    // Serve API & health routes via Rust Router; delegate all other paths to Static Assets (SPA)
    if path == "/health" || path.starts_with("/api/") {
        let router = Router::new()
            .get_async("/health", handle_health)
            .get_async("/api/v1/projects", handle_list_projects)
            .post_async("/api/v1/projects/import", handle_import_project)
            .get_async("/api/v1/projects/:id", handle_get_project)
            .post_async("/api/v1/projects/:id/sync", handle_sync_project)
            .get_async("/api/v1/projects/:id/tree", handle_project_tree)
            .get_async("/api/v1/projects/:id/file", handle_project_file)
            .post_async("/api/v1/profiles/:username/import", handle_import_profile)
            .get_async("/api/v1/museums/:id", handle_get_museum)
            .patch_async("/api/v1/museums/:id", handle_update_museum)
            .get_async("/api/v1/museums/:id/exhibits", handle_list_exhibits)
            .patch_async("/api/v1/exhibits/:id", handle_update_exhibit)
            .get_async("/api/v1/collections", handle_list_collections)
            .post_async("/api/v1/collections", handle_create_collection)
            .patch_async("/api/v1/collections/:id", handle_update_collection)
            .post_async(
                "/api/v1/collections/:id/projects",
                handle_add_collection_project,
            )
            .delete_async(
                "/api/v1/collections/:id/projects/:project_id",
                handle_remove_collection_project,
            );

        let resp = router.run(req, env).await?;
        return with_security_headers(resp, true);
    }

    // Serve static frontend assets (including SPA fallback handled by wrangler [assets])
    if let Ok(assets) = env.assets("ASSETS") {
        let resp = assets.fetch_request(req).await?;
        return with_security_headers(resp, false);
    }

    with_security_headers(json_error(404, "NOT_FOUND", "Resource not found"), true)
}

async fn handle_health(_req: Request, ctx: RouteContext<()>) -> Result<Response> {
    let db = ctx.env.d1("DB")?;
    let db_ok = db::check_db_health(&db).await;
    let payload = HealthResponse {
        status: if db_ok {
            "ok".into()
        } else {
            "degraded".into()
        },
        service: "code-museum-worker".into(),
        version: env!("CARGO_PKG_VERSION").into(),
        database: if db_ok {
            "connected".into()
        } else {
            "unavailable".into()
        },
        admin_editing_enabled: is_admin_editing_enabled(&ctx.env),
        timestamp: Utc::now().to_rfc3339(),
    };
    Response::from_json(&payload)
}

async fn handle_get_museum(_req: Request, ctx: RouteContext<()>) -> Result<Response> {
    let museum_id = ctx.param("id").map(String::as_str).unwrap_or("default");
    let db = ctx.env.d1("DB")?;
    let admin_enabled = is_admin_editing_enabled(&ctx.env);

    let Some(museum) = db::get_museum(&db, museum_id, admin_enabled).await? else {
        return Ok(json_error(404, "MUSEUM_NOT_FOUND", "Museum not found"));
    };

    let exhibits = db::list_exhibits(&db, museum_id).await?;
    let collections = db::list_collections(&db, museum_id).await?;
    let technologies = db::list_technologies(&db).await?;

    Response::from_json(&MuseumOverviewResponse {
        museum,
        exhibits,
        collections,
        technologies,
    })
}

async fn handle_update_museum(mut req: Request, ctx: RouteContext<()>) -> Result<Response> {
    if let Err(resp) = require_admin_auth(&req, &ctx.env) {
        return Ok(resp);
    }

    let museum_id = ctx.param("id").map(String::as_str).unwrap_or("default");
    let body: UpdateMuseumRequest = match req.json().await {
        Ok(v) => v,
        Err(_) => return Ok(json_error(400, "INVALID_JSON", "Invalid JSON payload")),
    };

    let name = match body.name {
        Some(n) => match validate_museum_name(&n) {
            Ok(valid) => Some(valid),
            Err(e) => return Ok(json_error(400, "VALIDATION_ERROR", &e.to_string())),
        },
        None => None,
    };

    let description = match body.description {
        Some(d) => match validate_museum_description(&d) {
            Ok(valid) => Some(valid),
            Err(e) => return Ok(json_error(400, "VALIDATION_ERROR", &e.to_string())),
        },
        None => None,
    };

    let theme = match body.theme {
        Some(t) => match ThemePreset::parse(&t) {
            Some(valid) => Some(valid.as_str().to_string()),
            None => {
                return Ok(json_error(
                    400,
                    "INVALID_THEME",
                    "Unsupported museum theme preset",
                ))
            }
        },
        None => None,
    };

    let accent_color = match body.accent_color {
        Some(c) => {
            let upper = c.trim().to_ascii_uppercase();
            if ALLOWED_ACCENTS.contains(&upper.as_str()) {
                Some(upper)
            } else {
                return Ok(json_error(
                    400,
                    "INVALID_ACCENT",
                    "Accent color must belong to the curated museum palette",
                ));
            }
        }
        None => None,
    };

    let db = ctx.env.d1("DB")?;
    let updated = db::update_museum(
        &db,
        museum_id,
        name,
        description,
        theme,
        accent_color,
        is_admin_editing_enabled(&ctx.env),
    )
    .await?;

    match updated {
        Some(museum) => Response::from_json(&museum),
        None => Ok(json_error(404, "MUSEUM_NOT_FOUND", "Museum not found")),
    }
}

async fn handle_list_exhibits(_req: Request, ctx: RouteContext<()>) -> Result<Response> {
    let museum_id = ctx.param("id").map(String::as_str).unwrap_or("default");
    let db = ctx.env.d1("DB")?;
    let exhibits = db::list_exhibits(&db, museum_id).await?;
    Response::from_json(&exhibits)
}

async fn handle_update_exhibit(mut req: Request, ctx: RouteContext<()>) -> Result<Response> {
    if let Err(resp) = require_admin_auth(&req, &ctx.env) {
        return Ok(resp);
    }

    let exhibit_id = match ctx.param("id") {
        Some(id) => id.clone(),
        None => return Ok(json_error(400, "MISSING_ID", "Missing exhibit ID")),
    };

    let body: UpdateExhibitRequest = match req.json().await {
        Ok(v) => v,
        Err(_) => return Ok(json_error(400, "INVALID_JSON", "Invalid JSON payload")),
    };

    let room = match body.room {
        Some(r) => match RoomKind::parse(&r) {
            Some(valid) => Some(valid.as_str().to_string()),
            None => return Ok(json_error(400, "INVALID_ROOM", "Unknown gallery room")),
        },
        None => None,
    };

    let pedestal = match body.pedestal_type {
        Some(p) => match PedestalType::parse(&p) {
            Some(valid) => Some(valid.as_str().to_string()),
            None => return Ok(json_error(400, "INVALID_PEDESTAL", "Unknown pedestal type")),
        },
        None => None,
    };

    let db = ctx.env.d1("DB")?;
    match db::update_exhibit(
        &db,
        &exhibit_id,
        room,
        pedestal,
        body.position,
        body.featured,
    )
    .await?
    {
        Some(exhibit) => Response::from_json(&exhibit),
        None => Ok(json_error(404, "EXHIBIT_NOT_FOUND", "Exhibit not found")),
    }
}

async fn handle_list_projects(req: Request, ctx: RouteContext<()>) -> Result<Response> {
    let url = req.url()?;
    let mut filter = ProjectFilterQuery::default();
    for (k, v) in url.query_pairs() {
        match k.as_ref() {
            "q" => filter.q = Some(v.into_owned()),
            "language" => filter.language = Some(v.into_owned()),
            "technology" => filter.technology = Some(v.into_owned()),
            "collection_id" => filter.collection_id = Some(v.into_owned()),
            "sort" => filter.sort = Some(v.into_owned()),
            _ => {}
        }
    }

    let db = ctx.env.d1("DB")?;
    let projects = db::list_projects(&db, &filter).await?;
    Response::from_json(&projects)
}

async fn handle_get_project(_req: Request, ctx: RouteContext<()>) -> Result<Response> {
    let project_id = match ctx.param("id") {
        Some(id) => id.clone(),
        None => return Ok(json_error(400, "MISSING_ID", "Missing project ID")),
    };

    let db = ctx.env.d1("DB")?;
    match db::get_project_by_id(&db, &project_id).await? {
        Some(project) => Response::from_json(&project),
        None => Ok(json_error(404, "PROJECT_NOT_FOUND", "Project not found")),
    }
}

async fn handle_import_project(mut req: Request, ctx: RouteContext<()>) -> Result<Response> {
    let body: ImportProjectRequest = match req.json().await {
        Ok(v) => v,
        Err(_) => return Ok(json_error(400, "INVALID_JSON", "Invalid JSON payload")),
    };

    let parsed = match parse_github_url(&body.repository_url) {
        Ok(repo) => repo,
        Err(e) => return Ok(json_error(400, "INVALID_GITHUB_URL", &e.to_string())),
    };

    let requested_room = body.room.as_deref().and_then(RoomKind::parse);
    let requested_pedestal = body.pedestal_type.as_deref().and_then(PedestalType::parse);

    let fetched = match fetch_public_repository(&parsed, &ctx.env).await {
        Ok(data) => data,
        Err(GithubFetchError::NotFound) => {
            return Ok(json_error(
                404,
                "GITHUB_REPO_NOT_FOUND",
                "Public GitHub repository not found.",
            ));
        }
        Err(GithubFetchError::RateLimited) => {
            return Ok(json_error(
                429,
                "GITHUB_RATE_LIMITED",
                "GitHub API rate limit reached. Configure GITHUB_TOKEN or retry later.",
            ));
        }
        Err(GithubFetchError::Upstream(msg)) => {
            return Ok(json_error(502, "GITHUB_UPSTREAM_ERROR", &msg));
        }
    };

    let db = ctx.env.d1("DB")?;
    let (project, exhibit, created) = db::upsert_github_project(
        &db,
        "default",
        &fetched,
        requested_room,
        requested_pedestal,
        body.collection_id.as_deref(),
    )
    .await?;

    let resp = Response::from_json(&ImportProjectResponse {
        project,
        exhibit,
        created,
    })?;
    Ok(if created { resp.with_status(201) } else { resp })
}

async fn handle_sync_project(_req: Request, ctx: RouteContext<()>) -> Result<Response> {
    let project_id = match ctx.param("id") {
        Some(id) => id.clone(),
        None => return Ok(json_error(400, "MISSING_ID", "Missing project ID")),
    };

    let db = ctx.env.d1("DB")?;
    let Some(existing) = db::get_project_by_id(&db, &project_id).await? else {
        return Ok(json_error(404, "PROJECT_NOT_FOUND", "Project not found"));
    };

    let parsed = match parse_github_url(&existing.repository_url) {
        Ok(p) => p,
        Err(e) => return Ok(json_error(400, "INVALID_GITHUB_URL", &e.to_string())),
    };

    let fetched = match fetch_public_repository(&parsed, &ctx.env).await {
        Ok(data) => data,
        Err(GithubFetchError::NotFound) => {
            return Ok(json_error(
                404,
                "GITHUB_REPO_NOT_FOUND",
                "Repository is no longer publicly accessible on GitHub.",
            ));
        }
        Err(GithubFetchError::RateLimited) => {
            return Ok(json_error(
                429,
                "GITHUB_RATE_LIMITED",
                "GitHub API rate limit reached. Try again later.",
            ));
        }
        Err(GithubFetchError::Upstream(msg)) => {
            return Ok(json_error(502, "GITHUB_UPSTREAM_ERROR", &msg));
        }
    };

    let (project, exhibit, _) =
        db::upsert_github_project(&db, "default", &fetched, None, None, None).await?;

    Response::from_json(&ImportProjectResponse {
        project,
        exhibit,
        created: false,
    })
}

async fn handle_import_profile(_req: Request, ctx: RouteContext<()>) -> Result<Response> {
    let username = match ctx.param("username") {
        Some(u) if is_valid_github_owner(u) => u.clone(),
        _ => {
            return Ok(json_error(
                400,
                "INVALID_GITHUB_USERNAME",
                "Please provide a valid GitHub username.",
            ));
        }
    };

    let fetched = match fetch_public_profile_repos(&username, &ctx.env).await {
        Ok(p) => p,
        Err(GithubFetchError::NotFound) => {
            return Ok(json_error(
                404,
                "GITHUB_USER_NOT_FOUND",
                "Public GitHub user not found.",
            ));
        }
        Err(GithubFetchError::RateLimited) => {
            return Ok(json_error(
                429,
                "GITHUB_RATE_LIMITED",
                "GitHub API rate limit reached.",
            ));
        }
        Err(GithubFetchError::Upstream(msg)) => {
            return Ok(json_error(502, "GITHUB_UPSTREAM_ERROR", &msg));
        }
    };

    let db = ctx.env.d1("DB")?;
    let museum_id = format!("u-{}", fetched.login.to_ascii_lowercase());
    let museum_title = format!("{} — Code Museum", fetched.display_name);
    db::ensure_profile_museum(&db, &museum_id, &museum_title, &fetched.bio, &fetched.login).await?;

    let pedestals = [
        PedestalType::BrushedBronze,
        PedestalType::GlassVitrine,
        PedestalType::Obsidian,
        PedestalType::Marble,
    ];
    let mut imported_count = 0usize;
    for (idx, repo) in fetched.repos.iter().enumerate() {
        let room = if idx < 4 {
            Some(RoomKind::MainHall)
        } else {
            None
        };
        let pedestal = Some(pedestals[idx % pedestals.len()]);
        if db::upsert_github_project(&db, &museum_id, repo, room, pedestal, None)
            .await
            .is_ok()
        {
            imported_count += 1;
        }
    }

    let admin_enabled = is_admin_editing_enabled(&ctx.env);
    let museum = db::get_museum(&db, &museum_id, admin_enabled)
        .await?
        .ok_or_else(|| Error::RustError("Profile museum missing".into()))?;
    let exhibits = db::list_exhibits(&db, &museum_id).await?;
    let collections = db::list_collections(&db, &museum_id).await?;
    let technologies = db::list_technologies(&db).await?;

    Response::from_json(&ImportProfileResponse {
        museum_id,
        username: fetched.login.clone(),
        share_path: format!("/u/{}", fetched.login),
        imported_count,
        overview: MuseumOverviewResponse {
            museum,
            exhibits,
            collections,
            technologies,
        },
    })
}

async fn handle_project_tree(req: Request, ctx: RouteContext<()>) -> Result<Response> {
    let project_id = match ctx.param("id") {
        Some(id) => id.clone(),
        None => return Ok(json_error(400, "MISSING_ID", "Missing project ID")),
    };
    let url = req.url()?;
    let raw_path = url
        .query_pairs()
        .find(|(k, _)| k == "path")
        .map(|(_, v)| v.into_owned())
        .unwrap_or_default();

    let rel_path = match validate_repo_relative_path(&raw_path) {
        Ok(p) => p,
        Err(e) => return Ok(json_error(400, "INVALID_PATH", &e.to_string())),
    };

    let db = ctx.env.d1("DB")?;
    let Some(project) = db::get_project_by_id(&db, &project_id).await? else {
        return Ok(json_error(404, "PROJECT_NOT_FOUND", "Project not found"));
    };
    let parsed = match parse_github_url(&project.repository_url) {
        Ok(p) => p,
        Err(e) => return Ok(json_error(400, "INVALID_GITHUB_URL", &e.to_string())),
    };

    match fetch_repo_tree_and_commits(&parsed, &rel_path, &ctx.env).await {
        Ok((entries, commits)) => Response::from_json(&RepoTreeResponse {
            path: rel_path,
            entries,
            commits,
        }),
        Err(GithubFetchError::NotFound) => Ok(json_error(
            404,
            "PATH_NOT_FOUND",
            "Repository path not found on GitHub.",
        )),
        Err(GithubFetchError::RateLimited) => Ok(json_error(
            429,
            "GITHUB_RATE_LIMITED",
            "GitHub API rate limit reached.",
        )),
        Err(GithubFetchError::Upstream(msg)) => Ok(json_error(502, "GITHUB_UPSTREAM_ERROR", &msg)),
    }
}

async fn handle_project_file(req: Request, ctx: RouteContext<()>) -> Result<Response> {
    let project_id = match ctx.param("id") {
        Some(id) => id.clone(),
        None => return Ok(json_error(400, "MISSING_ID", "Missing project ID")),
    };
    let url = req.url()?;
    let raw_path = url
        .query_pairs()
        .find(|(k, _)| k == "path")
        .map(|(_, v)| v.into_owned())
        .unwrap_or_default();

    let rel_path = match validate_repo_relative_path(&raw_path) {
        Ok(p) if !p.is_empty() => p,
        _ => return Ok(json_error(400, "INVALID_PATH", "File path is required")),
    };

    let db = ctx.env.d1("DB")?;
    let Some(project) = db::get_project_by_id(&db, &project_id).await? else {
        return Ok(json_error(404, "PROJECT_NOT_FOUND", "Project not found"));
    };
    let parsed = match parse_github_url(&project.repository_url) {
        Ok(p) => p,
        Err(e) => return Ok(json_error(400, "INVALID_GITHUB_URL", &e.to_string())),
    };

    match fetch_repo_file_content(&parsed, &rel_path, &ctx.env).await {
        Ok(file) => Response::from_json(&file),
        Err(GithubFetchError::NotFound) => Ok(json_error(
            404,
            "FILE_NOT_FOUND",
            "File not found on GitHub.",
        )),
        Err(GithubFetchError::RateLimited) => Ok(json_error(
            429,
            "GITHUB_RATE_LIMITED",
            "GitHub API rate limit reached.",
        )),
        Err(GithubFetchError::Upstream(msg)) => Ok(json_error(502, "GITHUB_UPSTREAM_ERROR", &msg)),
    }
}

async fn handle_list_collections(_req: Request, ctx: RouteContext<()>) -> Result<Response> {
    let db = ctx.env.d1("DB")?;
    let collections = db::list_collections(&db, "default").await?;
    Response::from_json(&collections)
}

async fn handle_create_collection(mut req: Request, ctx: RouteContext<()>) -> Result<Response> {
    if let Err(resp) = require_admin_auth(&req, &ctx.env) {
        return Ok(resp);
    }

    let body: CreateCollectionRequest = match req.json().await {
        Ok(v) => v,
        Err(_) => return Ok(json_error(400, "INVALID_JSON", "Invalid JSON payload")),
    };

    let name = match validate_collection_name(&body.name) {
        Ok(n) => n,
        Err(e) => return Ok(json_error(400, "VALIDATION_ERROR", &e.to_string())),
    };
    let desc = body.description.unwrap_or_default().trim().to_string();

    let db = ctx.env.d1("DB")?;
    let created = db::create_collection(&db, "default", &name, &desc).await?;
    Ok(Response::from_json(&created)?.with_status(201))
}

async fn handle_update_collection(mut req: Request, ctx: RouteContext<()>) -> Result<Response> {
    if let Err(resp) = require_admin_auth(&req, &ctx.env) {
        return Ok(resp);
    }

    let collection_id = match ctx.param("id") {
        Some(id) => id.clone(),
        None => return Ok(json_error(400, "MISSING_ID", "Missing collection ID")),
    };

    let body: UpdateCollectionRequest = match req.json().await {
        Ok(v) => v,
        Err(_) => return Ok(json_error(400, "INVALID_JSON", "Invalid JSON payload")),
    };

    let name = match body.name {
        Some(n) => match validate_collection_name(&n) {
            Ok(valid) => Some(valid),
            Err(e) => return Ok(json_error(400, "VALIDATION_ERROR", &e.to_string())),
        },
        None => None,
    };

    let db = ctx.env.d1("DB")?;
    match db::update_collection(&db, &collection_id, name, body.description).await? {
        Some(col) => Response::from_json(&col),
        None => Ok(json_error(
            404,
            "COLLECTION_NOT_FOUND",
            "Collection not found",
        )),
    }
}

async fn handle_add_collection_project(
    mut req: Request,
    ctx: RouteContext<()>,
) -> Result<Response> {
    if let Err(resp) = require_admin_auth(&req, &ctx.env) {
        return Ok(resp);
    }

    let collection_id = match ctx.param("id") {
        Some(id) => id.clone(),
        None => return Ok(json_error(400, "MISSING_ID", "Missing collection ID")),
    };

    let body: AddProjectToCollectionRequest = match req.json().await {
        Ok(v) => v,
        Err(_) => return Ok(json_error(400, "INVALID_JSON", "Invalid JSON payload")),
    };

    let db = ctx.env.d1("DB")?;
    db::add_project_to_collection(
        &db,
        &collection_id,
        &body.project_id,
        body.position.unwrap_or(0),
    )
    .await?;
    Response::from_json(&serde_json::json!({ "ok": true }))
}

async fn handle_remove_collection_project(req: Request, ctx: RouteContext<()>) -> Result<Response> {
    if let Err(resp) = require_admin_auth(&req, &ctx.env) {
        return Ok(resp);
    }

    let collection_id = match ctx.param("id") {
        Some(id) => id.clone(),
        None => return Ok(json_error(400, "MISSING_ID", "Missing collection ID")),
    };
    let project_id = match ctx.param("project_id") {
        Some(id) => id.clone(),
        None => return Ok(json_error(400, "MISSING_PROJECT_ID", "Missing project ID")),
    };

    let db = ctx.env.d1("DB")?;
    db::remove_project_from_collection(&db, &collection_id, &project_id).await?;
    Response::from_json(&serde_json::json!({ "ok": true }))
}

fn with_security_headers(mut resp: Response, is_api: bool) -> Result<Response> {
    let headers = resp.headers_mut();
    headers.set("X-Content-Type-Options", "nosniff")?;
    headers.set("X-Frame-Options", "DENY")?;
    headers.set("Referrer-Policy", "strict-origin-when-cross-origin")?;
    headers.set(
        "Permissions-Policy",
        "camera=(), microphone=(), geolocation=()",
    )?;
    headers.set(
        "Content-Security-Policy",
        "default-src 'self'; script-src 'self' 'unsafe-inline' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline' https://fonts.googleapis.com; font-src 'self' https://fonts.gstatic.com; img-src 'self' data: blob:; connect-src 'self'; frame-ancestors 'none'; base-uri 'self'",
    )?;
    if is_api {
        headers.set("Cache-Control", "no-store")?;
    }
    Ok(resp)
}
