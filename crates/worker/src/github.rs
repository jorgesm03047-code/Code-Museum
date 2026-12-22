use std::collections::BTreeMap;

use base64::Engine;
use code_museum_domain::{sanitize_readme, validate_safe_external_url, ParsedGithubRepo};
use code_museum_shared::{RepoCommitDto, RepoFileContentResponse, RepoFileEntryDto};
use serde::Deserialize;
use worker::{Env, Fetch, Headers, Method, Request, RequestInit};

#[derive(Debug, Clone)]
pub struct FetchedGithubRepo {
    pub github_id: i64,
    pub owner: String,
    pub name: String,
    pub description: Option<String>,
    pub repository_url: String,
    pub homepage_url: Option<String>,
    pub primary_language: Option<String>,
    pub languages: BTreeMap<String, i64>,
    pub topics: Vec<String>,
    pub license: Option<String>,
    pub default_branch: Option<String>,
    pub stars: i64,
    pub forks: i64,
    pub readme: Option<String>,
    pub repo_created_at: Option<String>,
    pub repo_updated_at: Option<String>,
}

#[derive(Debug)]
pub enum GithubFetchError {
    NotFound,
    RateLimited,
    Upstream(String),
}

#[derive(Debug, Deserialize)]
struct GithubRepoResponse {
    id: i64,
    name: String,
    owner: GithubOwner,
    html_url: String,
    description: Option<String>,
    homepage: Option<String>,
    language: Option<String>,
    stargazers_count: i64,
    forks_count: i64,
    default_branch: Option<String>,
    topics: Option<Vec<String>>,
    license: Option<GithubLicense>,
    created_at: Option<String>,
    updated_at: Option<String>,
    private: Option<bool>,
}

#[derive(Debug, Deserialize)]
struct GithubOwner {
    login: String,
}

#[derive(Debug, Deserialize)]
struct GithubLicense {
    spdx_id: Option<String>,
    name: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GithubReadmeResponse {
    content: Option<String>,
    encoding: Option<String>,
}

pub async fn fetch_public_repository(
    repo: &ParsedGithubRepo,
    env: &Env,
) -> Result<FetchedGithubRepo, GithubFetchError> {
    let token = env
        .secret("GITHUB_TOKEN")
        .ok()
        .map(|s| s.to_string())
        .filter(|s| !s.trim().is_empty());

    // Build fixed GitHub API URLs from validated owner/name only (prevents SSRF).
    let base_url = format!("https://api.github.com/repos/{}/{}", repo.owner, repo.name);

    let repo_text = github_get(&base_url, token.as_deref()).await?;
    let meta: GithubRepoResponse = serde_json::from_str(&repo_text)
        .map_err(|e| GithubFetchError::Upstream(format!("Failed to parse GitHub metadata: {e}")))?;

    if meta.private.unwrap_or(false) {
        return Err(GithubFetchError::NotFound);
    }

    // Fetch language breakdown (best effort; do not fail import if unavailable)
    let languages = match github_get(&format!("{base_url}/languages"), token.as_deref()).await {
        Ok(raw) => serde_json::from_str::<BTreeMap<String, i64>>(&raw).unwrap_or_default(),
        Err(_) => BTreeMap::new(),
    };

    // Fetch README (best effort; base64 decoded & sanitized to prevent HTML/XSS injection)
    let readme = match github_get(&format!("{base_url}/readme"), token.as_deref()).await {
        Ok(raw) => serde_json::from_str::<GithubReadmeResponse>(&raw)
            .ok()
            .and_then(|r| {
                if r.encoding.as_deref() == Some("base64") {
                    let compact: String = r
                        .content
                        .unwrap_or_default()
                        .chars()
                        .filter(|c| !c.is_whitespace())
                        .collect();
                    base64::engine::general_purpose::STANDARD
                        .decode(compact)
                        .ok()
                        .and_then(|bytes| String::from_utf8(bytes).ok())
                        .map(|text| sanitize_readme(&text, 24_000))
                } else {
                    r.content.map(|text| sanitize_readme(&text, 24_000))
                }
            }),
        Err(_) => None,
    };

    let license = meta.license.and_then(|l| {
        l.spdx_id
            .filter(|id| id != "NOASSERTION" && !id.is_empty())
            .or(l.name)
    });

    let homepage_url = meta
        .homepage
        .as_deref()
        .and_then(validate_safe_external_url);

    Ok(FetchedGithubRepo {
        github_id: meta.id,
        owner: meta.owner.login,
        name: meta.name,
        description: meta.description,
        repository_url: meta.html_url,
        homepage_url,
        primary_language: meta.language,
        languages,
        topics: meta.topics.unwrap_or_default(),
        license,
        default_branch: meta.default_branch,
        stars: meta.stargazers_count,
        forks: meta.forks_count,
        readme,
        repo_created_at: meta.created_at,
        repo_updated_at: meta.updated_at,
    })
}

async fn github_get(url: &str, token: Option<&str>) -> Result<String, GithubFetchError> {
    let headers = Headers::new();
    let _ = headers.set(
        "User-Agent",
        "Code-Museum/0.1 (+https://github.com/jorgesm03047-code/Code-Museum)",
    );
    let _ = headers.set("Accept", "application/vnd.github+json");
    let _ = headers.set("X-GitHub-Api-Version", "2022-11-28");
    if let Some(tok) = token {
        let _ = headers.set("Authorization", &format!("Bearer {}", tok.trim()));
    }

    let mut init = RequestInit::new();
    init.with_method(Method::Get).with_headers(headers);

    let req = Request::new_with_init(url, &init)
        .map_err(|e| GithubFetchError::Upstream(format!("Failed to build request: {e}")))?;

    let mut resp = Fetch::Request(req)
        .send()
        .await
        .map_err(|e| GithubFetchError::Upstream(format!("GitHub request failed: {e}")))?;

    let status = resp.status_code();
    if status == 404 {
        return Err(GithubFetchError::NotFound);
    }
    if status == 403 || status == 429 {
        return Err(GithubFetchError::RateLimited);
    }
    if !(200..300).contains(&status) {
        return Err(GithubFetchError::Upstream(format!(
            "GitHub API returned HTTP {status}"
        )));
    }

    let text = resp
        .text()
        .await
        .map_err(|e| GithubFetchError::Upstream(format!("Failed to read GitHub body: {e}")))?;

    // Guard against unexpectedly large responses inside Workers memory limits
    if text.len() > 2 * 1024 * 1024 {
        return Err(GithubFetchError::Upstream(
            "GitHub API response exceeded safety limit".into(),
        ));
    }

    Ok(text)
}

#[derive(Debug, Deserialize)]
struct GithubUserProfile {
    login: String,
    name: Option<String>,
    bio: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GithubContentEntry {
    name: String,
    path: String,
    #[serde(rename = "type")]
    entry_type: String,
    size: Option<i64>,
    content: Option<String>,
    encoding: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GithubCommitItem {
    sha: String,
    html_url: String,
    commit: GithubCommitInner,
}

#[derive(Debug, Deserialize)]
struct GithubCommitInner {
    message: String,
    author: Option<GithubCommitAuthor>,
}

#[derive(Debug, Deserialize)]
struct GithubCommitAuthor {
    name: Option<String>,
    date: Option<String>,
}

pub struct FetchedGithubProfile {
    pub login: String,
    pub display_name: String,
    pub bio: String,
    pub repos: Vec<FetchedGithubRepo>,
}

/// Fetches a public GitHub user's profile and their top public repositories (up to 10)
/// to generate a personal 3D Code Museum portfolio in one click.
pub async fn fetch_public_profile_repos(
    username: &str,
    env: &Env,
) -> Result<FetchedGithubProfile, GithubFetchError> {
    let token = env
        .secret("GITHUB_TOKEN")
        .ok()
        .map(|s| s.to_string())
        .filter(|s| !s.trim().is_empty());

    let user_url = format!("https://api.github.com/users/{username}");
    let user_raw = github_get(&user_url, token.as_deref()).await?;
    let profile: GithubUserProfile = serde_json::from_str(&user_raw)
        .map_err(|e| GithubFetchError::Upstream(format!("Failed to parse GitHub user: {e}")))?;

    let repos_url = format!(
        "https://api.github.com/users/{username}/repos?sort=updated&per_page=14&type=owner"
    );
    let repos_raw = github_get(&repos_url, token.as_deref()).await?;
    let raw_repos: Vec<GithubRepoResponse> = serde_json::from_str(&repos_raw)
        .map_err(|e| GithubFetchError::Upstream(format!("Failed to parse GitHub repos: {e}")))?;

    let mut repos = Vec::new();
    for meta in raw_repos
        .into_iter()
        .filter(|r| !r.private.unwrap_or(false))
        .take(10)
    {
        let license = meta.license.and_then(|l| {
            l.spdx_id
                .filter(|id| id != "NOASSERTION" && !id.is_empty())
                .or(l.name)
        });
        let homepage_url = meta
            .homepage
            .as_deref()
            .and_then(validate_safe_external_url);

        let mut languages = BTreeMap::new();
        if let Some(ref lang) = meta.language {
            languages.insert(lang.clone(), 100);
        }

        repos.push(FetchedGithubRepo {
            github_id: meta.id,
            owner: meta.owner.login,
            name: meta.name,
            description: meta.description,
            repository_url: meta.html_url,
            homepage_url,
            primary_language: meta.language,
            languages,
            topics: meta.topics.unwrap_or_default(),
            license,
            default_branch: meta.default_branch,
            stars: meta.stargazers_count,
            forks: meta.forks_count,
            readme: None,
            repo_created_at: meta.created_at,
            repo_updated_at: meta.updated_at,
        });
    }

    let display_name = profile
        .name
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| profile.login.clone());
    let bio = profile
        .bio
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| format!("Curated 3D code exhibition for @{}.", profile.login));

    Ok(FetchedGithubProfile {
        login: profile.login,
        display_name,
        bio,
        repos,
    })
}

/// Lists directory contents and recent commits for a public repository.
pub async fn fetch_repo_tree_and_commits(
    repo: &ParsedGithubRepo,
    rel_path: &str,
    env: &Env,
) -> Result<(Vec<RepoFileEntryDto>, Vec<RepoCommitDto>), GithubFetchError> {
    let token = env
        .secret("GITHUB_TOKEN")
        .ok()
        .map(|s| s.to_string())
        .filter(|s| !s.trim().is_empty());

    let contents_url = if rel_path.is_empty() {
        format!(
            "https://api.github.com/repos/{}/{}/contents",
            repo.owner, repo.name
        )
    } else {
        format!(
            "https://api.github.com/repos/{}/{}/contents/{}",
            repo.owner, repo.name, rel_path
        )
    };

    let raw_entries = github_get(&contents_url, token.as_deref()).await?;
    let mut entries: Vec<RepoFileEntryDto> =
        serde_json::from_str::<Vec<GithubContentEntry>>(&raw_entries)
            .unwrap_or_default()
            .into_iter()
            .map(|e| RepoFileEntryDto {
                name: e.name,
                path: e.path,
                entry_type: e.entry_type,
                size: e.size.unwrap_or(0),
            })
            .collect();

    // Directories first, then alphabetical
    entries.sort_by(|a, b| {
        let a_dir = a.entry_type == "dir";
        let b_dir = b.entry_type == "dir";
        b_dir.cmp(&a_dir).then_with(|| {
            a.name
                .to_ascii_lowercase()
                .cmp(&b.name.to_ascii_lowercase())
        })
    });

    let commits = if rel_path.is_empty() {
        let commits_url = format!(
            "https://api.github.com/repos/{}/{}/commits?per_page=8",
            repo.owner, repo.name
        );
        match github_get(&commits_url, token.as_deref()).await {
            Ok(raw) => serde_json::from_str::<Vec<GithubCommitItem>>(&raw)
                .unwrap_or_default()
                .into_iter()
                .map(|c| {
                    let first_line = c
                        .commit
                        .message
                        .lines()
                        .next()
                        .unwrap_or("")
                        .trim()
                        .to_string();
                    RepoCommitDto {
                        sha: c.sha.chars().take(7).collect(),
                        message: first_line,
                        author: c
                            .commit
                            .author
                            .as_ref()
                            .and_then(|a| a.name.clone())
                            .unwrap_or_else(|| "Unknown".into()),
                        date: c
                            .commit
                            .author
                            .as_ref()
                            .and_then(|a| a.date.clone())
                            .unwrap_or_default(),
                        url: c.html_url,
                    }
                })
                .collect(),
            Err(_) => Vec::new(),
        }
    } else {
        Vec::new()
    };

    Ok((entries, commits))
}

/// Fetches a single source file's text contents (capped at 128 KB).
pub async fn fetch_repo_file_content(
    repo: &ParsedGithubRepo,
    rel_path: &str,
    env: &Env,
) -> Result<RepoFileContentResponse, GithubFetchError> {
    let token = env
        .secret("GITHUB_TOKEN")
        .ok()
        .map(|s| s.to_string())
        .filter(|s| !s.trim().is_empty());

    let url = format!(
        "https://api.github.com/repos/{}/{}/contents/{}",
        repo.owner, repo.name, rel_path
    );
    let raw = github_get(&url, token.as_deref()).await?;
    let entry: GithubContentEntry = serde_json::from_str(&raw)
        .map_err(|e| GithubFetchError::Upstream(format!("Failed to parse file payload: {e}")))?;

    if entry.entry_type != "file" {
        return Err(GithubFetchError::Upstream(
            "Requested path is not a file".into(),
        ));
    }

    let decoded = if entry.encoding.as_deref() == Some("base64") {
        let compact: String = entry
            .content
            .unwrap_or_default()
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect();
        base64::engine::general_purpose::STANDARD
            .decode(compact)
            .ok()
            .and_then(|bytes| String::from_utf8(bytes).ok())
            .unwrap_or_else(|| "// Binary or non-UTF8 file cannot be displayed as text.".into())
    } else {
        entry.content.unwrap_or_default()
    };

    const MAX_LEN: usize = 64_000;
    let truncated = decoded.len() > MAX_LEN;
    let content: String = decoded.chars().take(MAX_LEN).collect();

    Ok(RepoFileContentResponse {
        path: entry.path,
        name: entry.name,
        size: entry.size.unwrap_or(0),
        content,
        truncated,
    })
}
