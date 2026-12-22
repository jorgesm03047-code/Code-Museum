use crate::models::DomainError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedGithubRepo {
    pub owner: String,
    pub name: String,
}

impl ParsedGithubRepo {
    pub fn canonical_url(&self) -> String {
        format!("https://github.com/{}/{}", self.owner, self.name)
    }

    pub fn full_name(&self) -> String {
        format!("{}/{}", self.owner, self.name)
    }
}

/// Strictly validates a public GitHub repository HTTPS URL to prevent SSRF,
/// malformed hosts, credential injection, or path traversal.
pub fn parse_github_url(raw: &str) -> Result<ParsedGithubRepo, DomainError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(DomainError::InvalidGithubUrl(
            "Repository URL cannot be empty".into(),
        ));
    }
    if trimmed.len() > 256 {
        return Err(DomainError::InvalidGithubUrl(
            "Repository URL exceeds maximum allowed length".into(),
        ));
    }

    let without_scheme = trimmed
        .strip_prefix("https://github.com/")
        .or_else(|| trimmed.strip_prefix("https://www.github.com/"))
        .ok_or_else(|| {
            DomainError::InvalidGithubUrl(
                "URL must start with https://github.com/<owner>/<repository>".into(),
            )
        })?;

    if without_scheme.contains('@')
        || without_scheme.contains('?')
        || without_scheme.contains('#')
        || without_scheme.contains('\\')
        || without_scheme.contains("..")
    {
        return Err(DomainError::InvalidGithubUrl(
            "URL contains disallowed characters or query parameters".into(),
        ));
    }

    let cleaned = without_scheme.trim_end_matches('/');
    let segments: Vec<&str> = cleaned.split('/').collect();
    if segments.len() != 2 {
        return Err(DomainError::InvalidGithubUrl(
            "URL must specify exactly <owner>/<repository>".into(),
        ));
    }

    let owner = segments[0];
    let repo = segments[1].strip_suffix(".git").unwrap_or(segments[1]);

    if !is_valid_github_owner(owner) {
        return Err(DomainError::InvalidGithubUrl(format!(
            "Invalid GitHub owner '{}'",
            owner
        )));
    }

    if !is_valid_github_repo(repo) {
        return Err(DomainError::InvalidGithubUrl(format!(
            "Invalid GitHub repository name '{}'",
            repo
        )));
    }

    Ok(ParsedGithubRepo {
        owner: owner.to_string(),
        name: repo.to_string(),
    })
}

pub fn is_valid_github_owner(owner: &str) -> bool {
    if owner.is_empty() || owner.len() > 39 {
        return false;
    }
    if owner.starts_with('-') || owner.ends_with('-') || owner.contains("--") {
        return false;
    }
    owner
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

/// Validates a relative repository file path for safe GitHub Contents API lookups.
pub fn validate_repo_relative_path(raw: &str) -> Result<String, DomainError> {
    let trimmed = raw.trim().trim_start_matches('/').trim_end_matches('/');
    if trimmed.len() > 300 {
        return Err(DomainError::Validation(
            "Path exceeds maximum length".into(),
        ));
    }
    if trimmed.contains("..")
        || trimmed.contains('\\')
        || trimmed.contains('?')
        || trimmed.contains('#')
    {
        return Err(DomainError::Validation("Invalid repository path".into()));
    }
    Ok(trimmed.to_string())
}

fn is_valid_github_repo(repo: &str) -> bool {
    if repo.is_empty() || repo.len() > 100 || repo == "." || repo == ".." {
        return false;
    }
    repo.bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.')
}

/// Validates an optional homepage or demo URL, allowing only http/https schemes.
pub fn validate_safe_external_url(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 512 {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    if !(lower.starts_with("https://") || lower.starts_with("http://")) {
        return None;
    }
    if trimmed.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return None;
    }
    // Reject obvious local/private hosts in demo links
    let after_scheme = trimmed.split("://").nth(1)?;
    let host = after_scheme.split('/').next()?.to_ascii_lowercase();
    if host.is_empty()
        || host.starts_with("localhost")
        || host.starts_with("127.")
        || host.starts_with("10.")
        || host.starts_with("192.168.")
        || host.starts_with("[::1]")
    {
        return None;
    }
    Some(trimmed.to_string())
}

pub fn validate_museum_name(name: &str) -> Result<String, DomainError> {
    let trimmed = name.trim();
    if trimmed.len() < 2 || trimmed.len() > 80 {
        return Err(DomainError::Validation(
            "Museum name must be between 2 and 80 characters".into(),
        ));
    }
    Ok(trimmed.to_string())
}

pub fn validate_museum_description(desc: &str) -> Result<String, DomainError> {
    let trimmed = desc.trim();
    if trimmed.len() > 400 {
        return Err(DomainError::Validation(
            "Museum description cannot exceed 400 characters".into(),
        ));
    }
    Ok(trimmed.to_string())
}

pub fn validate_collection_name(name: &str) -> Result<String, DomainError> {
    let trimmed = name.trim();
    if trimmed.len() < 2 || trimmed.len() > 64 {
        return Err(DomainError::Validation(
            "Collection name must be between 2 and 64 characters".into(),
        ));
    }
    Ok(trimmed.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_valid_github_urls() {
        let parsed = parse_github_url("https://github.com/rust-lang/rust").unwrap();
        assert_eq!(parsed.owner, "rust-lang");
        assert_eq!(parsed.name, "rust");

        let with_git = parse_github_url("  https://github.com/leptos-rs/leptos.git/  ").unwrap();
        assert_eq!(with_git.owner, "leptos-rs");
        assert_eq!(with_git.name, "leptos");
    }

    #[test]
    fn rejects_non_https_or_ssrf_urls() {
        assert!(parse_github_url("http://github.com/rust-lang/rust").is_err());
        assert!(parse_github_url("https://evil.com/rust-lang/rust").is_err());
        assert!(parse_github_url("https://github.com/rust-lang/rust?tab=readme").is_err());
        assert!(parse_github_url("https://github.com/rust-lang/../secret").is_err());
        assert!(parse_github_url("https://github.com/user@evil/repo").is_err());
        assert!(parse_github_url("https://github.com/only-owner").is_err());
    }

    #[test]
    fn validates_external_urls_safely() {
        assert_eq!(
            validate_safe_external_url("https://leptos.dev"),
            Some("https://leptos.dev".into())
        );
        assert_eq!(validate_safe_external_url("javascript:alert(1)"), None);
        assert_eq!(validate_safe_external_url("http://127.0.0.1:8080"), None);
    }
}
