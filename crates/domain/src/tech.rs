use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::models::RoomKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TechCategory {
    Language,
    Framework,
    Tool,
}

impl TechCategory {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Language => "language",
            Self::Framework => "framework",
            Self::Tool => "tool",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct TechSpec {
    pub slug: &'static str,
    pub name: &'static str,
    pub category: TechCategory,
    pub logo_path: &'static str,
    pub accent_hex: &'static str,
}

const TECHNOLOGIES: &[TechSpec] = &[
    // Languages (13)
    TechSpec {
        slug: "rust",
        name: "Rust",
        category: TechCategory::Language,
        logo_path: "/assets/logos/rust.svg",
        accent_hex: "#DEA584",
    },
    TechSpec {
        slug: "python",
        name: "Python",
        category: TechCategory::Language,
        logo_path: "/assets/logos/python.svg",
        accent_hex: "#3776AB",
    },
    TechSpec {
        slug: "javascript",
        name: "JavaScript",
        category: TechCategory::Language,
        logo_path: "/assets/logos/javascript.svg",
        accent_hex: "#F7DF1E",
    },
    TechSpec {
        slug: "typescript",
        name: "TypeScript",
        category: TechCategory::Language,
        logo_path: "/assets/logos/typescript.svg",
        accent_hex: "#3178C6",
    },
    TechSpec {
        slug: "java",
        name: "Java",
        category: TechCategory::Language,
        logo_path: "/assets/logos/java.svg",
        accent_hex: "#ED8B00",
    },
    TechSpec {
        slug: "c",
        name: "C",
        category: TechCategory::Language,
        logo_path: "/assets/logos/c.svg",
        accent_hex: "#A8B9CC",
    },
    TechSpec {
        slug: "cpp",
        name: "C++",
        category: TechCategory::Language,
        logo_path: "/assets/logos/cpp.svg",
        accent_hex: "#00599C",
    },
    TechSpec {
        slug: "csharp",
        name: "C#",
        category: TechCategory::Language,
        logo_path: "/assets/logos/csharp.svg",
        accent_hex: "#68217A",
    },
    TechSpec {
        slug: "go",
        name: "Go",
        category: TechCategory::Language,
        logo_path: "/assets/logos/go.svg",
        accent_hex: "#00ADD8",
    },
    TechSpec {
        slug: "kotlin",
        name: "Kotlin",
        category: TechCategory::Language,
        logo_path: "/assets/logos/kotlin.svg",
        accent_hex: "#7F52FF",
    },
    TechSpec {
        slug: "swift",
        name: "Swift",
        category: TechCategory::Language,
        logo_path: "/assets/logos/swift.svg",
        accent_hex: "#F05138",
    },
    TechSpec {
        slug: "php",
        name: "PHP",
        category: TechCategory::Language,
        logo_path: "/assets/logos/php.svg",
        accent_hex: "#777BB4",
    },
    TechSpec {
        slug: "ruby",
        name: "Ruby",
        category: TechCategory::Language,
        logo_path: "/assets/logos/ruby.svg",
        accent_hex: "#CC342D",
    },
    // Frameworks & Tools (17)
    TechSpec {
        slug: "react",
        name: "React",
        category: TechCategory::Framework,
        logo_path: "/assets/logos/react.svg",
        accent_hex: "#61DAFB",
    },
    TechSpec {
        slug: "vue",
        name: "Vue",
        category: TechCategory::Framework,
        logo_path: "/assets/logos/vue.svg",
        accent_hex: "#4FC08D",
    },
    TechSpec {
        slug: "angular",
        name: "Angular",
        category: TechCategory::Framework,
        logo_path: "/assets/logos/angular.svg",
        accent_hex: "#DD0031",
    },
    TechSpec {
        slug: "nextjs",
        name: "Next.js",
        category: TechCategory::Framework,
        logo_path: "/assets/logos/nextjs.svg",
        accent_hex: "#F1EEE8",
    },
    TechSpec {
        slug: "svelte",
        name: "Svelte",
        category: TechCategory::Framework,
        logo_path: "/assets/logos/svelte.svg",
        accent_hex: "#FF3E00",
    },
    TechSpec {
        slug: "leptos",
        name: "Leptos",
        category: TechCategory::Framework,
        logo_path: "/assets/logos/leptos.svg",
        accent_hex: "#EF3939",
    },
    TechSpec {
        slug: "axum",
        name: "Axum",
        category: TechCategory::Framework,
        logo_path: "/assets/logos/axum.svg",
        accent_hex: "#C9A86A",
    },
    TechSpec {
        slug: "fastapi",
        name: "FastAPI",
        category: TechCategory::Framework,
        logo_path: "/assets/logos/fastapi.svg",
        accent_hex: "#009688",
    },
    TechSpec {
        slug: "django",
        name: "Django",
        category: TechCategory::Framework,
        logo_path: "/assets/logos/django.svg",
        accent_hex: "#44B78B",
    },
    TechSpec {
        slug: "nodejs",
        name: "Node.js",
        category: TechCategory::Tool,
        logo_path: "/assets/logos/nodejs.svg",
        accent_hex: "#339933",
    },
    TechSpec {
        slug: "docker",
        name: "Docker",
        category: TechCategory::Tool,
        logo_path: "/assets/logos/docker.svg",
        accent_hex: "#2496ED",
    },
    TechSpec {
        slug: "git",
        name: "Git",
        category: TechCategory::Tool,
        logo_path: "/assets/logos/git.svg",
        accent_hex: "#F05032",
    },
    TechSpec {
        slug: "github",
        name: "GitHub",
        category: TechCategory::Tool,
        logo_path: "/assets/logos/github.svg",
        accent_hex: "#F1EEE8",
    },
    TechSpec {
        slug: "postgresql",
        name: "PostgreSQL",
        category: TechCategory::Tool,
        logo_path: "/assets/logos/postgresql.svg",
        accent_hex: "#4169E1",
    },
    TechSpec {
        slug: "sqlite",
        name: "SQLite",
        category: TechCategory::Tool,
        logo_path: "/assets/logos/sqlite.svg",
        accent_hex: "#003B57",
    },
    TechSpec {
        slug: "cloudflare",
        name: "Cloudflare",
        category: TechCategory::Tool,
        logo_path: "/assets/logos/cloudflare.svg",
        accent_hex: "#F38020",
    },
    TechSpec {
        slug: "webassembly",
        name: "WebAssembly",
        category: TechCategory::Tool,
        logo_path: "/assets/logos/webassembly.svg",
        accent_hex: "#654FF0",
    },
];

pub fn canonical_technologies() -> &'static [TechSpec] {
    TECHNOLOGIES
}

pub fn normalize_tech_slug(raw: &str) -> Option<&'static str> {
    let key = raw.trim().to_ascii_lowercase();
    match key.as_str() {
        "rust" | "rs" | "cargo" => Some("rust"),
        "python" | "py" | "python3" => Some("python"),
        "javascript" | "js" | "ecmascript" => Some("javascript"),
        "typescript" | "ts" => Some("typescript"),
        "java" => Some("java"),
        "c" => Some("c"),
        "c++" | "cpp" | "cxx" => Some("cpp"),
        "c#" | "csharp" | "dotnet" => Some("csharp"),
        "go" | "golang" => Some("go"),
        "kotlin" | "kt" => Some("kotlin"),
        "swift" => Some("swift"),
        "php" => Some("php"),
        "ruby" | "rb" => Some("ruby"),
        "react" | "reactjs" => Some("react"),
        "vue" | "vuejs" | "vue.js" => Some("vue"),
        "angular" | "angularjs" => Some("angular"),
        "next" | "nextjs" | "next.js" => Some("nextjs"),
        "svelte" | "sveltekit" => Some("svelte"),
        "leptos" => Some("leptos"),
        "axum" => Some("axum"),
        "fastapi" => Some("fastapi"),
        "django" => Some("django"),
        "node" | "nodejs" | "node.js" => Some("nodejs"),
        "docker" | "dockerfile" => Some("docker"),
        "git" => Some("git"),
        "github" => Some("github"),
        "postgres" | "postgresql" => Some("postgresql"),
        "sqlite" | "sqlite3" | "d1" => Some("sqlite"),
        "cloudflare" | "cloudflare-workers" | "wrangler" => Some("cloudflare"),
        "wasm" | "webassembly" | "wasm-bindgen" => Some("webassembly"),
        _ => None,
    }
}

/// Detects canonical technologies from GitHub metadata without inventing unsupported entries.
pub fn detect_technologies(
    primary_language: Option<&str>,
    languages: &[String],
    topics: &[String],
    description: Option<&str>,
) -> Vec<String> {
    let mut found = BTreeSet::new();

    if let Some(lang) = primary_language {
        if let Some(slug) = normalize_tech_slug(lang) {
            found.insert(slug.to_string());
        }
    }

    for lang in languages {
        if let Some(slug) = normalize_tech_slug(lang) {
            found.insert(slug.to_string());
        }
    }

    for topic in topics {
        if let Some(slug) = normalize_tech_slug(topic) {
            found.insert(slug.to_string());
        }
    }

    if let Some(desc) = description {
        let lower = desc.to_ascii_lowercase();
        let keyword_checks = [
            ("leptos", "leptos"),
            ("axum", "axum"),
            ("fastapi", "fastapi"),
            ("django", "django"),
            ("next.js", "nextjs"),
            ("nextjs", "nextjs"),
            ("svelte", "svelte"),
            ("react", "react"),
            ("vue", "vue"),
            ("angular", "angular"),
            ("cloudflare", "cloudflare"),
            ("webassembly", "webassembly"),
            ("wasm", "webassembly"),
            ("docker", "docker"),
            ("postgres", "postgresql"),
            ("sqlite", "sqlite"),
            ("node.js", "nodejs"),
        ];
        for (needle, slug) in keyword_checks {
            if lower.contains(needle) {
                found.insert(slug.to_string());
            }
        }
    }

    found.into_iter().collect()
}

/// Chooses the most fitting gallery room based on detected technologies.
pub fn suggest_room(
    primary_language: Option<&str>,
    tech_slugs: &[String],
    featured: bool,
) -> RoomKind {
    if featured {
        return RoomKind::FeaturedCollection;
    }

    let has_framework = tech_slugs.iter().any(|slug| {
        TECHNOLOGIES
            .iter()
            .find(|spec| spec.slug == slug)
            .map(|spec| spec.category == TechCategory::Framework)
            .unwrap_or(false)
    });

    if has_framework {
        return RoomKind::FrameworkHall;
    }

    if primary_language.and_then(normalize_tech_slug).is_some() {
        return RoomKind::LanguageGallery;
    }

    RoomKind::MainHall
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_languages_and_frameworks() {
        assert_eq!(normalize_tech_slug("C++"), Some("cpp"));
        assert_eq!(normalize_tech_slug("C#"), Some("csharp"));
        assert_eq!(normalize_tech_slug("Next.js"), Some("nextjs"));
        assert_eq!(normalize_tech_slug("wasm"), Some("webassembly"));
        assert_eq!(normalize_tech_slug("unknown-lang"), None);
    }

    #[test]
    fn detects_technologies_and_suggests_rooms() {
        let detected = detect_technologies(
            Some("Rust"),
            &["Rust".into(), "JavaScript".into()],
            &["leptos".into(), "cloudflare-workers".into(), "wasm".into()],
            Some("Interactive 3D app built with WebAssembly"),
        );
        assert!(detected.contains(&"rust".to_string()));
        assert!(detected.contains(&"leptos".to_string()));
        assert!(detected.contains(&"cloudflare".to_string()));
        assert!(detected.contains(&"webassembly".to_string()));
        assert_eq!(
            suggest_room(Some("Rust"), &detected, false),
            RoomKind::FrameworkHall
        );
        assert_eq!(
            suggest_room(Some("Rust"), &["rust".into()], false),
            RoomKind::LanguageGallery
        );
    }
}
