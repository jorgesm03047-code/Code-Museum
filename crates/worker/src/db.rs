use std::collections::{BTreeMap, HashMap};

use chrono::Utc;
use code_museum_domain::{detect_technologies, suggest_room, PedestalType, RoomKind, SortOrder};
use code_museum_shared::{
    CollectionDto, ExhibitDto, MuseumDto, ProjectDto, ProjectFilterQuery, TechnologyDto,
};
use serde::Deserialize;
use uuid::Uuid;
use worker::wasm_bindgen::JsValue;
use worker::{D1Database, Result};

use crate::github::FetchedGithubRepo;

#[derive(Debug, Deserialize)]
struct MuseumRow {
    id: String,
    name: String,
    description: String,
    theme: String,
    accent_color: String,
    owner_id: String,
    created_at: String,
    updated_at: String,
}

#[derive(Debug, Deserialize)]
struct TechnologyRow {
    id: String,
    name: String,
    slug: String,
    logo_path: String,
    category: String,
    accent_hex: String,
}

#[derive(Debug, Deserialize)]
struct ProjectRow {
    id: String,
    github_id: Option<i64>,
    owner: String,
    name: String,
    description: Option<String>,
    repository_url: String,
    homepage_url: Option<String>,
    primary_language: Option<String>,
    languages_json: String,
    topics_json: String,
    license: Option<String>,
    default_branch: Option<String>,
    stars: i64,
    forks: i64,
    readme: Option<String>,
    is_demo: i64,
    demo_source_note: Option<String>,
    repo_created_at: Option<String>,
    repo_updated_at: Option<String>,
    last_synced_at: String,
    created_at: String,
}

#[derive(Debug, Deserialize)]
struct ProjectTechJoinRow {
    project_id: String,
    technology_id: String,
}

#[derive(Debug, Deserialize)]
struct CollectionRow {
    id: String,
    museum_id: String,
    name: String,
    description: String,
}

#[derive(Debug, Deserialize)]
struct CollectionProjectRow {
    collection_id: String,
    project_id: String,
}

#[derive(Debug, Deserialize)]
struct ExhibitRow {
    id: String,
    museum_id: String,
    project_id: String,
    room: String,
    pedestal_type: String,
    position: i64,
    featured: i64,
}

pub async fn check_db_health(db: &D1Database) -> bool {
    db.prepare("SELECT 1 AS ok")
        .first::<serde_json::Value>(None)
        .await
        .is_ok()
}

pub async fn get_museum(
    db: &D1Database,
    museum_id: &str,
    admin_editing_enabled: bool,
) -> Result<Option<MuseumDto>> {
    let row = db
        .prepare(
            "SELECT id, name, description, theme, accent_color, owner_id, created_at, updated_at \
             FROM museums WHERE id = ?1",
        )
        .bind(&[JsValue::from_str(museum_id)])?
        .first::<MuseumRow>(None)
        .await?;

    Ok(row.map(|r| MuseumDto {
        id: r.id,
        name: r.name,
        description: r.description,
        theme: r.theme,
        accent_color: r.accent_color,
        owner_id: r.owner_id,
        admin_editing_enabled,
        created_at: r.created_at,
        updated_at: r.updated_at,
    }))
}

pub async fn ensure_profile_museum(
    db: &D1Database,
    museum_id: &str,
    name: &str,
    description: &str,
    owner_id: &str,
) -> Result<()> {
    let now = Utc::now().to_rfc3339();
    db.prepare(
        "INSERT INTO museums (id, name, description, theme, accent_color, owner_id, created_at, updated_at) \
         VALUES (?1, ?2, ?3, 'obsidian-gallery', '#C9A86A', ?4, ?5, ?6) \
         ON CONFLICT(id) DO UPDATE SET name = excluded.name, description = excluded.description, updated_at = excluded.updated_at",
    )
    .bind(&[
        JsValue::from_str(museum_id),
        JsValue::from_str(name),
        JsValue::from_str(description),
        JsValue::from_str(owner_id),
        JsValue::from_str(&now),
        JsValue::from_str(&now),
    ])?
    .run()
    .await?;
    Ok(())
}

pub async fn update_museum(
    db: &D1Database,
    museum_id: &str,
    name: Option<String>,
    description: Option<String>,
    theme: Option<String>,
    accent_color: Option<String>,
    admin_editing_enabled: bool,
) -> Result<Option<MuseumDto>> {
    let Some(existing) = get_museum(db, museum_id, admin_editing_enabled).await? else {
        return Ok(None);
    };

    let next_name = name.unwrap_or(existing.name);
    let next_desc = description.unwrap_or(existing.description);
    let next_theme = theme.unwrap_or(existing.theme);
    let next_accent = accent_color.unwrap_or(existing.accent_color);
    let now = Utc::now().to_rfc3339();

    db.prepare(
        "UPDATE museums SET name = ?1, description = ?2, theme = ?3, accent_color = ?4, updated_at = ?5 WHERE id = ?6",
    )
    .bind(&[
        JsValue::from_str(&next_name),
        JsValue::from_str(&next_desc),
        JsValue::from_str(&next_theme),
        JsValue::from_str(&next_accent),
        JsValue::from_str(&now),
        JsValue::from_str(museum_id),
    ])?
    .run()
    .await?;

    get_museum(db, museum_id, admin_editing_enabled).await
}

pub async fn list_technologies(db: &D1Database) -> Result<Vec<TechnologyDto>> {
    let rows = db
        .prepare("SELECT id, name, slug, logo_path, category, accent_hex FROM technologies ORDER BY category, name")
        .all()
        .await?
        .results::<TechnologyRow>()?;

    Ok(rows
        .into_iter()
        .map(|r| TechnologyDto {
            id: r.id,
            name: r.name,
            slug: r.slug,
            logo_path: r.logo_path,
            category: r.category,
            accent_hex: r.accent_hex,
        })
        .collect())
}

pub async fn list_projects(
    db: &D1Database,
    filter: &ProjectFilterQuery,
) -> Result<Vec<ProjectDto>> {
    let rows = db
        .prepare(
            "SELECT id, github_id, owner, name, description, repository_url, homepage_url, \
             primary_language, languages_json, topics_json, license, default_branch, stars, forks, \
             readme, is_demo, demo_source_note, repo_created_at, repo_updated_at, last_synced_at, created_at \
             FROM projects",
        )
        .all()
        .await?
        .results::<ProjectRow>()?;

    let mut projects = hydrate_projects(db, rows).await?;

    // Apply search, filters, and sorting cleanly in Rust
    if let Some(q) = filter.q.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let needle = q.to_ascii_lowercase();
        projects.retain(|p| {
            p.name.to_ascii_lowercase().contains(&needle)
                || p.owner.to_ascii_lowercase().contains(&needle)
                || p.description
                    .as_deref()
                    .unwrap_or("")
                    .to_ascii_lowercase()
                    .contains(&needle)
                || p.primary_language
                    .as_deref()
                    .unwrap_or("")
                    .to_ascii_lowercase()
                    .contains(&needle)
                || p.technologies.iter().any(|t| {
                    t.name.to_ascii_lowercase().contains(&needle)
                        || t.slug.to_ascii_lowercase().contains(&needle)
                })
        });
    }

    if let Some(lang) = filter
        .language
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let needle = lang.to_ascii_lowercase();
        projects.retain(|p| {
            p.primary_language
                .as_deref()
                .map(|l| l.to_ascii_lowercase() == needle)
                .unwrap_or(false)
        });
    }

    if let Some(tech) = filter
        .technology
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let needle = tech.to_ascii_lowercase();
        projects.retain(|p| {
            p.technologies
                .iter()
                .any(|t| t.slug == needle || t.name.to_ascii_lowercase() == needle)
        });
    }

    if let Some(col_id) = filter
        .collection_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        projects.retain(|p| p.collection_ids.iter().any(|id| id == col_id));
    }

    let sort = SortOrder::parse(filter.sort.as_deref().unwrap_or("recent"));
    match sort {
        SortOrder::Recent => projects.sort_by(|a, b| b.last_synced_at.cmp(&a.last_synced_at)),
        SortOrder::Name => projects.sort_by(|a, b| {
            a.name
                .to_ascii_lowercase()
                .cmp(&b.name.to_ascii_lowercase())
        }),
        SortOrder::Stars => projects.sort_by(|a, b| b.stars.cmp(&a.stars)),
        SortOrder::Language => projects.sort_by(|a, b| {
            a.primary_language
                .as_deref()
                .unwrap_or("zzz")
                .to_ascii_lowercase()
                .cmp(
                    &b.primary_language
                        .as_deref()
                        .unwrap_or("zzz")
                        .to_ascii_lowercase(),
                )
        }),
    }

    Ok(projects)
}

pub async fn get_project_by_id(db: &D1Database, project_id: &str) -> Result<Option<ProjectDto>> {
    let row = db
        .prepare(
            "SELECT id, github_id, owner, name, description, repository_url, homepage_url, \
             primary_language, languages_json, topics_json, license, default_branch, stars, forks, \
             readme, is_demo, demo_source_note, repo_created_at, repo_updated_at, last_synced_at, created_at \
             FROM projects WHERE id = ?1",
        )
        .bind(&[JsValue::from_str(project_id)])?
        .first::<ProjectRow>(None)
        .await?;

    let Some(row) = row else {
        return Ok(None);
    };
    let mut list = hydrate_projects(db, vec![row]).await?;
    Ok(list.pop())
}

pub async fn list_exhibits(db: &D1Database, museum_id: &str) -> Result<Vec<ExhibitDto>> {
    let exhibit_rows = db
        .prepare(
            "SELECT id, museum_id, project_id, room, pedestal_type, position, featured \
             FROM exhibits WHERE museum_id = ?1 ORDER BY room, position ASC",
        )
        .bind(&[JsValue::from_str(museum_id)])?
        .all()
        .await?
        .results::<ExhibitRow>()?;

    let projects = list_projects(db, &ProjectFilterQuery::default()).await?;
    let project_map: HashMap<String, ProjectDto> =
        projects.into_iter().map(|p| (p.id.clone(), p)).collect();

    let mut exhibits = Vec::with_capacity(exhibit_rows.len());
    for row in exhibit_rows {
        if let Some(project) = project_map.get(&row.project_id) {
            exhibits.push(ExhibitDto {
                id: row.id,
                museum_id: row.museum_id,
                project_id: row.project_id,
                room: row.room,
                pedestal_type: row.pedestal_type,
                position: row.position,
                featured: row.featured != 0,
                project: project.clone(),
            });
        }
    }
    Ok(exhibits)
}

pub async fn update_exhibit(
    db: &D1Database,
    exhibit_id: &str,
    room: Option<String>,
    pedestal_type: Option<String>,
    position: Option<i64>,
    featured: Option<bool>,
) -> Result<Option<ExhibitDto>> {
    let existing = db
        .prepare(
            "SELECT id, museum_id, project_id, room, pedestal_type, position, featured \
             FROM exhibits WHERE id = ?1",
        )
        .bind(&[JsValue::from_str(exhibit_id)])?
        .first::<ExhibitRow>(None)
        .await?;

    let Some(row) = existing else {
        return Ok(None);
    };

    let next_room = room.unwrap_or(row.room);
    let next_pedestal = pedestal_type.unwrap_or(row.pedestal_type);
    let next_pos = position.unwrap_or(row.position);
    let next_featured = featured
        .map(|f| if f { 1 } else { 0 })
        .unwrap_or(row.featured);

    db.prepare(
        "UPDATE exhibits SET room = ?1, pedestal_type = ?2, position = ?3, featured = ?4 WHERE id = ?5",
    )
    .bind(&[
        JsValue::from_str(&next_room),
        JsValue::from_str(&next_pedestal),
        JsValue::from_f64(next_pos as f64),
        JsValue::from_f64(next_featured as f64),
        JsValue::from_str(exhibit_id),
    ])?
    .run()
    .await?;

    let Some(project) = get_project_by_id(db, &row.project_id).await? else {
        return Ok(None);
    };

    Ok(Some(ExhibitDto {
        id: row.id,
        museum_id: row.museum_id,
        project_id: row.project_id,
        room: next_room,
        pedestal_type: next_pedestal,
        position: next_pos,
        featured: next_featured != 0,
        project,
    }))
}

pub async fn list_collections(db: &D1Database, museum_id: &str) -> Result<Vec<CollectionDto>> {
    let rows = db
        .prepare("SELECT id, museum_id, name, description FROM collections WHERE museum_id = ?1 ORDER BY name")
        .bind(&[JsValue::from_str(museum_id)])?
        .all()
        .await?
        .results::<CollectionRow>()?;

    let joins = db
        .prepare("SELECT collection_id, project_id FROM collection_projects ORDER BY position ASC")
        .all()
        .await?
        .results::<CollectionProjectRow>()?;

    let mut by_col: HashMap<String, Vec<String>> = HashMap::new();
    for j in joins {
        by_col
            .entry(j.collection_id)
            .or_default()
            .push(j.project_id);
    }

    Ok(rows
        .into_iter()
        .map(|r| CollectionDto {
            project_ids: by_col.remove(&r.id).unwrap_or_default(),
            id: r.id,
            museum_id: r.museum_id,
            name: r.name,
            description: r.description,
        })
        .collect())
}

pub async fn create_collection(
    db: &D1Database,
    museum_id: &str,
    name: &str,
    description: &str,
) -> Result<CollectionDto> {
    let id = format!("col-{}", Uuid::new_v4().simple());
    let now = Utc::now().to_rfc3339();
    db.prepare(
        "INSERT INTO collections (id, museum_id, name, description, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
    )
    .bind(&[
        JsValue::from_str(&id),
        JsValue::from_str(museum_id),
        JsValue::from_str(name),
        JsValue::from_str(description),
        JsValue::from_str(&now),
    ])?
    .run()
    .await?;

    Ok(CollectionDto {
        id,
        museum_id: museum_id.to_string(),
        name: name.to_string(),
        description: description.to_string(),
        project_ids: Vec::new(),
    })
}

pub async fn update_collection(
    db: &D1Database,
    collection_id: &str,
    name: Option<String>,
    description: Option<String>,
) -> Result<Option<CollectionDto>> {
    let existing = db
        .prepare("SELECT id, museum_id, name, description FROM collections WHERE id = ?1")
        .bind(&[JsValue::from_str(collection_id)])?
        .first::<CollectionRow>(None)
        .await?;

    let Some(row) = existing else {
        return Ok(None);
    };

    let next_name = name.unwrap_or(row.name);
    let next_desc = description.unwrap_or(row.description);

    db.prepare("UPDATE collections SET name = ?1, description = ?2 WHERE id = ?3")
        .bind(&[
            JsValue::from_str(&next_name),
            JsValue::from_str(&next_desc),
            JsValue::from_str(collection_id),
        ])?
        .run()
        .await?;

    let joins = db
        .prepare("SELECT collection_id, project_id FROM collection_projects WHERE collection_id = ?1 ORDER BY position ASC")
        .bind(&[JsValue::from_str(collection_id)])?
        .all()
        .await?
        .results::<CollectionProjectRow>()?;

    Ok(Some(CollectionDto {
        id: row.id,
        museum_id: row.museum_id,
        name: next_name,
        description: next_desc,
        project_ids: joins.into_iter().map(|j| j.project_id).collect(),
    }))
}

pub async fn add_project_to_collection(
    db: &D1Database,
    collection_id: &str,
    project_id: &str,
    position: i64,
) -> Result<()> {
    db.prepare(
        "INSERT OR REPLACE INTO collection_projects (collection_id, project_id, position) VALUES (?1, ?2, ?3)",
    )
    .bind(&[
        JsValue::from_str(collection_id),
        JsValue::from_str(project_id),
        JsValue::from_f64(position as f64),
    ])?
    .run()
    .await?;
    Ok(())
}

pub async fn remove_project_from_collection(
    db: &D1Database,
    collection_id: &str,
    project_id: &str,
) -> Result<()> {
    db.prepare("DELETE FROM collection_projects WHERE collection_id = ?1 AND project_id = ?2")
        .bind(&[
            JsValue::from_str(collection_id),
            JsValue::from_str(project_id),
        ])?
        .run()
        .await?;
    Ok(())
}

/// Upserts an imported or synced GitHub repository into D1, links detected canonical
/// technologies, and ensures an exhibit exists in a compatible gallery room.
pub async fn upsert_github_project(
    db: &D1Database,
    museum_id: &str,
    repo: &FetchedGithubRepo,
    requested_room: Option<RoomKind>,
    requested_pedestal: Option<PedestalType>,
    collection_id: Option<&str>,
) -> Result<(ProjectDto, ExhibitDto, bool)> {
    let now = Utc::now().to_rfc3339();
    let languages_json = serde_json::to_string(&repo.languages).unwrap_or_else(|_| "{}".into());
    let topics_json = serde_json::to_string(&repo.topics).unwrap_or_else(|_| "[]".into());

    let existing = db
        .prepare("SELECT id FROM projects WHERE repository_url = ?1 OR github_id = ?2")
        .bind(&[
            JsValue::from_str(&repo.repository_url),
            JsValue::from_f64(repo.github_id as f64),
        ])?
        .first::<serde_json::Value>(None)
        .await?;

    let (project_id, created) = if let Some(val) = existing {
        let id = val
            .get("id")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string();
        db.prepare(
            "UPDATE projects SET github_id = ?1, owner = ?2, name = ?3, description = ?4, \
             repository_url = ?5, homepage_url = ?6, primary_language = ?7, languages_json = ?8, \
             topics_json = ?9, license = ?10, default_branch = ?11, stars = ?12, forks = ?13, \
             readme = ?14, is_demo = 0, demo_source_note = NULL, repo_created_at = ?15, \
             repo_updated_at = ?16, last_synced_at = ?17 WHERE id = ?18",
        )
        .bind(&[
            JsValue::from_f64(repo.github_id as f64),
            JsValue::from_str(&repo.owner),
            JsValue::from_str(&repo.name),
            opt_js(repo.description.as_deref()),
            JsValue::from_str(&repo.repository_url),
            opt_js(repo.homepage_url.as_deref()),
            opt_js(repo.primary_language.as_deref()),
            JsValue::from_str(&languages_json),
            JsValue::from_str(&topics_json),
            opt_js(repo.license.as_deref()),
            opt_js(repo.default_branch.as_deref()),
            JsValue::from_f64(repo.stars as f64),
            JsValue::from_f64(repo.forks as f64),
            opt_js(repo.readme.as_deref()),
            opt_js(repo.repo_created_at.as_deref()),
            opt_js(repo.repo_updated_at.as_deref()),
            JsValue::from_str(&now),
            JsValue::from_str(&id),
        ])?
        .run()
        .await?;
        (id, false)
    } else {
        let id = format!("proj-{}", Uuid::new_v4().simple());
        db.prepare(
            "INSERT INTO projects (id, github_id, owner, name, description, repository_url, homepage_url, \
             primary_language, languages_json, topics_json, license, default_branch, stars, forks, readme, \
             is_demo, demo_source_note, repo_created_at, repo_updated_at, last_synced_at, created_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, 0, NULL, ?16, ?17, ?18, ?19)",
        )
        .bind(&[
            JsValue::from_str(&id),
            JsValue::from_f64(repo.github_id as f64),
            JsValue::from_str(&repo.owner),
            JsValue::from_str(&repo.name),
            opt_js(repo.description.as_deref()),
            JsValue::from_str(&repo.repository_url),
            opt_js(repo.homepage_url.as_deref()),
            opt_js(repo.primary_language.as_deref()),
            JsValue::from_str(&languages_json),
            JsValue::from_str(&topics_json),
            opt_js(repo.license.as_deref()),
            opt_js(repo.default_branch.as_deref()),
            JsValue::from_f64(repo.stars as f64),
            JsValue::from_f64(repo.forks as f64),
            opt_js(repo.readme.as_deref()),
            opt_js(repo.repo_created_at.as_deref()),
            opt_js(repo.repo_updated_at.as_deref()),
            JsValue::from_str(&now),
            JsValue::from_str(&now),
        ])?
        .run()
        .await?;
        (id, true)
    };

    // Detect canonical technologies & sync join table
    let language_keys: Vec<String> = repo.languages.keys().cloned().collect();
    let detected = detect_technologies(
        repo.primary_language.as_deref(),
        &language_keys,
        &repo.topics,
        repo.description.as_deref(),
    );

    db.prepare("DELETE FROM project_technologies WHERE project_id = ?1")
        .bind(&[JsValue::from_str(&project_id)])?
        .run()
        .await?;

    let all_techs = list_technologies(db).await?;
    for slug in &detected {
        if let Some(tech) = all_techs.iter().find(|t| &t.slug == slug) {
            db.prepare(
                "INSERT OR IGNORE INTO project_technologies (project_id, technology_id) VALUES (?1, ?2)",
            )
            .bind(&[JsValue::from_str(&project_id), JsValue::from_str(&tech.id)])?
            .run()
            .await?;
        }
    }

    if let Some(col_id) = collection_id.filter(|s| !s.trim().is_empty()) {
        let _ = add_project_to_collection(db, col_id, &project_id, 99).await;
    }

    // Ensure exhibit exists in museum
    let existing_exhibit = db
        .prepare(
            "SELECT id, museum_id, project_id, room, pedestal_type, position, featured \
             FROM exhibits WHERE museum_id = ?1 AND project_id = ?2",
        )
        .bind(&[JsValue::from_str(museum_id), JsValue::from_str(&project_id)])?
        .first::<ExhibitRow>(None)
        .await?;

    let exhibit_row = if let Some(row) = existing_exhibit {
        row
    } else {
        let room = requested_room
            .unwrap_or_else(|| suggest_room(repo.primary_language.as_deref(), &detected, false));
        let pedestal = requested_pedestal.unwrap_or(PedestalType::Obsidian);
        let exhibit_id = format!("ex-{}", Uuid::new_v4().simple());

        let count_val = db
            .prepare("SELECT COUNT(*) AS cnt FROM exhibits WHERE museum_id = ?1 AND room = ?2")
            .bind(&[
                JsValue::from_str(museum_id),
                JsValue::from_str(room.as_str()),
            ])?
            .first::<serde_json::Value>(None)
            .await?;
        let position = count_val
            .and_then(|v| v.get("cnt").and_then(|c| c.as_i64()))
            .unwrap_or(0);

        db.prepare(
            "INSERT INTO exhibits (id, museum_id, project_id, room, pedestal_type, position, featured) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0)",
        )
        .bind(&[
            JsValue::from_str(&exhibit_id),
            JsValue::from_str(museum_id),
            JsValue::from_str(&project_id),
            JsValue::from_str(room.as_str()),
            JsValue::from_str(pedestal.as_str()),
            JsValue::from_f64(position as f64),
        ])?
        .run()
        .await?;

        ExhibitRow {
            id: exhibit_id,
            museum_id: museum_id.to_string(),
            project_id: project_id.clone(),
            room: room.as_str().to_string(),
            pedestal_type: pedestal.as_str().to_string(),
            position,
            featured: 0,
        }
    };

    let project = get_project_by_id(db, &project_id)
        .await?
        .ok_or_else(|| worker::Error::RustError("Upserted project not found".into()))?;

    let exhibit = ExhibitDto {
        id: exhibit_row.id,
        museum_id: exhibit_row.museum_id,
        project_id: exhibit_row.project_id,
        room: exhibit_row.room,
        pedestal_type: exhibit_row.pedestal_type,
        position: exhibit_row.position,
        featured: exhibit_row.featured != 0,
        project: project.clone(),
    };

    Ok((project, exhibit, created))
}

async fn hydrate_projects(db: &D1Database, rows: Vec<ProjectRow>) -> Result<Vec<ProjectDto>> {
    if rows.is_empty() {
        return Ok(Vec::new());
    }

    let techs = list_technologies(db).await?;
    let tech_by_id: HashMap<String, TechnologyDto> =
        techs.into_iter().map(|t| (t.id.clone(), t)).collect();

    let pt_rows = db
        .prepare("SELECT project_id, technology_id FROM project_technologies")
        .all()
        .await?
        .results::<ProjectTechJoinRow>()?;

    let mut tech_map: HashMap<String, Vec<TechnologyDto>> = HashMap::new();
    for join in pt_rows {
        if let Some(tech) = tech_by_id.get(&join.technology_id) {
            tech_map
                .entry(join.project_id)
                .or_default()
                .push(tech.clone());
        }
    }

    let cp_rows = db
        .prepare("SELECT collection_id, project_id FROM collection_projects")
        .all()
        .await?
        .results::<CollectionProjectRow>()?;

    let mut col_map: HashMap<String, Vec<String>> = HashMap::new();
    for join in cp_rows {
        col_map
            .entry(join.project_id)
            .or_default()
            .push(join.collection_id);
    }

    Ok(rows
        .into_iter()
        .map(|r| {
            let languages = serde_json::from_str::<BTreeMap<String, i64>>(&r.languages_json)
                .unwrap_or_default();
            let topics = serde_json::from_str::<Vec<String>>(&r.topics_json).unwrap_or_default();
            let mut technologies = tech_map.remove(&r.id).unwrap_or_default();
            let primary_slug = r
                .primary_language
                .as_deref()
                .and_then(code_museum_domain::normalize_tech_slug);
            technologies.sort_by_key(|t| {
                if primary_slug == Some(t.slug.as_str()) {
                    0
                } else if t.category == "language" {
                    1
                } else if t.category == "framework" {
                    2
                } else {
                    3
                }
            });
            let collection_ids = col_map.remove(&r.id).unwrap_or_default();

            ProjectDto {
                id: r.id,
                github_id: r.github_id,
                owner: r.owner,
                name: r.name,
                description: r.description,
                repository_url: r.repository_url,
                homepage_url: r.homepage_url,
                primary_language: r.primary_language,
                languages,
                topics,
                license: r.license,
                default_branch: r.default_branch,
                stars: r.stars,
                forks: r.forks,
                readme: r.readme,
                is_demo: r.is_demo != 0,
                demo_source_note: r.demo_source_note,
                technologies,
                collection_ids,
                repo_created_at: r.repo_created_at,
                repo_updated_at: r.repo_updated_at,
                last_synced_at: r.last_synced_at,
                created_at: r.created_at,
            }
        })
        .collect())
}

fn opt_js(value: Option<&str>) -> JsValue {
    match value {
        Some(v) => JsValue::from_str(v),
        None => JsValue::NULL,
    }
}
