use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum DomainError {
    #[error("Invalid GitHub repository URL: {0}")]
    InvalidGithubUrl(String),
    #[error("Validation error: {0}")]
    Validation(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RoomKind {
    MainHall,
    LanguageGallery,
    FrameworkHall,
    FeaturedCollection,
    ExperimentalWing,
}

impl RoomKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::MainHall => "main-hall",
            Self::LanguageGallery => "language-gallery",
            Self::FrameworkHall => "framework-hall",
            Self::FeaturedCollection => "featured-collection",
            Self::ExperimentalWing => "experimental-wing",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::MainHall => "Main Hall",
            Self::LanguageGallery => "Language Gallery",
            Self::FrameworkHall => "Framework Hall",
            Self::FeaturedCollection => "Featured Collection",
            Self::ExperimentalWing => "Experimental Wing",
        }
    }

    pub fn subtitle(&self) -> &'static str {
        match self {
            Self::MainHall => "Curated landmarks and museum entrance",
            Self::LanguageGallery => "Exhibitions organized by programming language",
            Self::FrameworkHall => "Systems built with modern frameworks and tools",
            Self::FeaturedCollection => "Highlighted pieces selected by the curator",
            Self::ExperimentalWing => "Reserved space for interactive prototypes",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "main-hall" | "main_hall" | "main" => Some(Self::MainHall),
            "language-gallery" | "language_gallery" | "languages" => Some(Self::LanguageGallery),
            "framework-hall" | "framework_hall" | "frameworks" => Some(Self::FrameworkHall),
            "featured-collection" | "featured_collection" | "featured" => {
                Some(Self::FeaturedCollection)
            }
            "experimental-wing" | "experimental_wing" | "experimental" => {
                Some(Self::ExperimentalWing)
            }
            _ => None,
        }
    }

    pub fn all() -> &'static [RoomKind] {
        &[
            Self::MainHall,
            Self::LanguageGallery,
            Self::FrameworkHall,
            Self::FeaturedCollection,
            Self::ExperimentalWing,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PedestalType {
    Obsidian,
    Marble,
    BrushedBronze,
    GlassVitrine,
}

impl PedestalType {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Obsidian => "obsidian",
            Self::Marble => "marble",
            Self::BrushedBronze => "brushed-bronze",
            Self::GlassVitrine => "glass-vitrine",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Obsidian => "Obsidian Plinth",
            Self::Marble => "Warm Limestone",
            Self::BrushedBronze => "Brushed Bronze",
            Self::GlassVitrine => "Glass Vitrine",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "obsidian" => Some(Self::Obsidian),
            "marble" | "limestone" => Some(Self::Marble),
            "brushed-bronze" | "bronze" => Some(Self::BrushedBronze),
            "glass-vitrine" | "vitrine" => Some(Self::GlassVitrine),
            _ => None,
        }
    }

    pub fn all() -> &'static [PedestalType] {
        &[
            Self::Obsidian,
            Self::Marble,
            Self::BrushedBronze,
            Self::GlassVitrine,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ThemePreset {
    ObsidianGallery,
    ArchitecturalSlate,
    WarmPavilion,
}

impl ThemePreset {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::ObsidianGallery => "obsidian-gallery",
            Self::ArchitecturalSlate => "architectural-slate",
            Self::WarmPavilion => "warm-pavilion",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "obsidian-gallery" | "obsidian" => Some(Self::ObsidianGallery),
            "architectural-slate" | "slate" => Some(Self::ArchitecturalSlate),
            "warm-pavilion" | "warm" => Some(Self::WarmPavilion),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SortOrder {
    Recent,
    Name,
    Stars,
    Language,
}

impl SortOrder {
    pub fn parse(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "name" => Self::Name,
            "stars" => Self::Stars,
            "language" => Self::Language,
            _ => Self::Recent,
        }
    }
}
