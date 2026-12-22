use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct HealthResponse {
    pub status: String,
    pub service: String,
    pub version: String,
    pub database: String,
    pub admin_editing_enabled: bool,
    pub timestamp: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ApiErrorResponse {
    pub code: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MuseumDto {
    pub id: String,
    pub name: String,
    pub description: String,
    pub theme: String,
    pub accent_color: String,
    pub owner_id: String,
    pub admin_editing_enabled: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TechnologyDto {
    pub id: String,
    pub name: String,
    pub slug: String,
    pub logo_path: String,
    pub category: String,
    pub accent_hex: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ProjectDto {
    pub id: String,
    pub github_id: Option<i64>,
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
    pub is_demo: bool,
    pub demo_source_note: Option<String>,
    pub technologies: Vec<TechnologyDto>,
    pub collection_ids: Vec<String>,
    pub repo_created_at: Option<String>,
    pub repo_updated_at: Option<String>,
    pub last_synced_at: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ExhibitDto {
    pub id: String,
    pub museum_id: String,
    pub project_id: String,
    pub room: String,
    pub pedestal_type: String,
    pub position: i64,
    pub featured: bool,
    pub project: ProjectDto,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CollectionDto {
    pub id: String,
    pub museum_id: String,
    pub name: String,
    pub description: String,
    pub project_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MuseumOverviewResponse {
    pub museum: MuseumDto,
    pub exhibits: Vec<ExhibitDto>,
    pub collections: Vec<CollectionDto>,
    pub technologies: Vec<TechnologyDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ImportProjectRequest {
    pub repository_url: String,
    pub room: Option<String>,
    pub pedestal_type: Option<String>,
    pub collection_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ImportProjectResponse {
    pub project: ProjectDto,
    pub exhibit: ExhibitDto,
    pub created: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct UpdateMuseumRequest {
    pub name: Option<String>,
    pub description: Option<String>,
    pub theme: Option<String>,
    pub accent_color: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct UpdateExhibitRequest {
    pub room: Option<String>,
    pub pedestal_type: Option<String>,
    pub position: Option<i64>,
    pub featured: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CreateCollectionRequest {
    pub name: String,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct UpdateCollectionRequest {
    pub name: Option<String>,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AddProjectToCollectionRequest {
    pub project_id: String,
    pub position: Option<i64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct ProjectFilterQuery {
    pub q: Option<String>,
    pub language: Option<String>,
    pub technology: Option<String>,
    pub collection_id: Option<String>,
    pub sort: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ImportProfileResponse {
    pub museum_id: String,
    pub username: String,
    pub share_path: String,
    pub imported_count: usize,
    pub overview: MuseumOverviewResponse,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RepoFileEntryDto {
    pub name: String,
    pub path: String,
    pub entry_type: String,
    pub size: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RepoCommitDto {
    pub sha: String,
    pub message: String,
    pub author: String,
    pub date: String,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RepoTreeResponse {
    pub path: String,
    pub entries: Vec<RepoFileEntryDto>,
    pub commits: Vec<RepoCommitDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RepoFileContentResponse {
    pub path: String,
    pub name: String,
    pub size: i64,
    pub content: String,
    pub truncated: bool,
}
