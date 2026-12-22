pub mod markdown;
pub mod models;
pub mod tech;
pub mod validation;

pub use markdown::{render_safe_markdown_html, sanitize_readme};
pub use models::{DomainError, PedestalType, RoomKind, SortOrder, ThemePreset};
pub use tech::{
    canonical_technologies, detect_technologies, normalize_tech_slug, suggest_room, TechCategory,
    TechSpec,
};
pub use validation::{
    is_valid_github_owner, parse_github_url, validate_collection_name, validate_museum_description,
    validate_museum_name, validate_repo_relative_path, validate_safe_external_url,
    ParsedGithubRepo,
};
