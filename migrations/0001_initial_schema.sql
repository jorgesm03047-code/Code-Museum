-- Code Museum initial D1 schema & curated demonstration seed
-- All timestamps are stored consistently in ISO-8601 UTC.

PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS museums (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    description TEXT NOT NULL,
    theme TEXT NOT NULL DEFAULT 'obsidian-gallery',
    accent_color TEXT NOT NULL DEFAULT '#C9A86A',
    owner_id TEXT NOT NULL DEFAULT 'curator',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS projects (
    id TEXT PRIMARY KEY,
    github_id INTEGER UNIQUE,
    owner TEXT NOT NULL,
    name TEXT NOT NULL,
    description TEXT,
    repository_url TEXT NOT NULL UNIQUE,
    homepage_url TEXT,
    primary_language TEXT,
    languages_json TEXT NOT NULL DEFAULT '{}',
    topics_json TEXT NOT NULL DEFAULT '[]',
    license TEXT,
    default_branch TEXT,
    stars INTEGER NOT NULL DEFAULT 0,
    forks INTEGER NOT NULL DEFAULT 0,
    readme TEXT,
    is_demo INTEGER NOT NULL DEFAULT 0,
    demo_source_note TEXT,
    repo_created_at TEXT,
    repo_updated_at TEXT,
    last_synced_at TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS technologies (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    slug TEXT NOT NULL UNIQUE,
    logo_path TEXT NOT NULL,
    category TEXT NOT NULL,
    accent_hex TEXT NOT NULL DEFAULT '#C9A86A'
);

CREATE TABLE IF NOT EXISTS project_technologies (
    project_id TEXT NOT NULL,
    technology_id TEXT NOT NULL,
    PRIMARY KEY (project_id, technology_id),
    FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE,
    FOREIGN KEY (technology_id) REFERENCES technologies(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS collections (
    id TEXT PRIMARY KEY,
    museum_id TEXT NOT NULL,
    name TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL,
    UNIQUE (museum_id, name),
    FOREIGN KEY (museum_id) REFERENCES museums(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS collection_projects (
    collection_id TEXT NOT NULL,
    project_id TEXT NOT NULL,
    position INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (collection_id, project_id),
    FOREIGN KEY (collection_id) REFERENCES collections(id) ON DELETE CASCADE,
    FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS exhibits (
    id TEXT PRIMARY KEY,
    museum_id TEXT NOT NULL,
    project_id TEXT NOT NULL,
    room TEXT NOT NULL DEFAULT 'main-hall',
    pedestal_type TEXT NOT NULL DEFAULT 'obsidian',
    position INTEGER NOT NULL DEFAULT 0,
    featured INTEGER NOT NULL DEFAULT 0,
    UNIQUE (museum_id, project_id),
    FOREIGN KEY (museum_id) REFERENCES museums(id) ON DELETE CASCADE,
    FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_projects_primary_language ON projects(primary_language);
CREATE INDEX IF NOT EXISTS idx_projects_stars ON projects(stars DESC);
CREATE INDEX IF NOT EXISTS idx_projects_owner_name ON projects(owner, name);
CREATE INDEX IF NOT EXISTS idx_exhibits_museum_room ON exhibits(museum_id, room, position);
CREATE INDEX IF NOT EXISTS idx_collection_projects_order ON collection_projects(collection_id, position);

-- Seed default museum
INSERT OR IGNORE INTO museums (id, name, description, theme, accent_color, owner_id, created_at, updated_at)
VALUES (
    'default',
    'Code Museum',
    'A museum of code. Curated open-source software architecture, languages, and frameworks displayed as interactive 3D exhibitions.',
    'obsidian-gallery',
    '#C9A86A',
    'curator',
    '2026-12-22T00:00:00Z',
    '2026-12-22T00:00:00Z'
);

-- Seed canonical 30 technologies (13 languages + 17 frameworks & tools)
INSERT OR IGNORE INTO technologies (id, name, slug, logo_path, category, accent_hex) VALUES
('tech-rust', 'Rust', 'rust', '/assets/logos/rust.svg', 'language', '#DEA584'),
('tech-python', 'Python', 'python', '/assets/logos/python.svg', 'language', '#3776AB'),
('tech-javascript', 'JavaScript', 'javascript', '/assets/logos/javascript.svg', 'language', '#F7DF1E'),
('tech-typescript', 'TypeScript', 'typescript', '/assets/logos/typescript.svg', 'language', '#3178C6'),
('tech-java', 'Java', 'java', '/assets/logos/java.svg', 'language', '#ED8B00'),
('tech-c', 'C', 'c', '/assets/logos/c.svg', 'language', '#A8B9CC'),
('tech-cpp', 'C++', 'cpp', '/assets/logos/cpp.svg', 'language', '#00599C'),
('tech-csharp', 'C#', 'csharp', '/assets/logos/csharp.svg', 'language', '#68217A'),
('tech-go', 'Go', 'go', '/assets/logos/go.svg', 'language', '#00ADD8'),
('tech-kotlin', 'Kotlin', 'kotlin', '/assets/logos/kotlin.svg', 'language', '#7F52FF'),
('tech-swift', 'Swift', 'swift', '/assets/logos/swift.svg', 'language', '#F05138'),
('tech-php', 'PHP', 'php', '/assets/logos/php.svg', 'language', '#777BB4'),
('tech-ruby', 'Ruby', 'ruby', '/assets/logos/ruby.svg', 'language', '#CC342D'),
('tech-react', 'React', 'react', '/assets/logos/react.svg', 'framework', '#61DAFB'),
('tech-vue', 'Vue', 'vue', '/assets/logos/vue.svg', 'framework', '#4FC08D'),
('tech-angular', 'Angular', 'angular', '/assets/logos/angular.svg', 'framework', '#DD0031'),
('tech-nextjs', 'Next.js', 'nextjs', '/assets/logos/nextjs.svg', 'framework', '#F1EEE8'),
('tech-svelte', 'Svelte', 'svelte', '/assets/logos/svelte.svg', 'framework', '#FF3E00'),
('tech-leptos', 'Leptos', 'leptos', '/assets/logos/leptos.svg', 'framework', '#EF3939'),
('tech-axum', 'Axum', 'axum', '/assets/logos/axum.svg', 'framework', '#C9A86A'),
('tech-fastapi', 'FastAPI', 'fastapi', '/assets/logos/fastapi.svg', 'framework', '#009688'),
('tech-django', 'Django', 'django', '/assets/logos/django.svg', 'framework', '#44B78B'),
('tech-nodejs', 'Node.js', 'nodejs', '/assets/logos/nodejs.svg', 'tool', '#339933'),
('tech-docker', 'Docker', 'docker', '/assets/logos/docker.svg', 'tool', '#2496ED'),
('tech-git', 'Git', 'git', '/assets/logos/git.svg', 'tool', '#F05032'),
('tech-github', 'GitHub', 'github', '/assets/logos/github.svg', 'tool', '#F1EEE8'),
('tech-postgresql', 'PostgreSQL', 'postgresql', '/assets/logos/postgresql.svg', 'tool', '#4169E1'),
('tech-sqlite', 'SQLite', 'sqlite', '/assets/logos/sqlite.svg', 'tool', '#003B57'),
('tech-cloudflare', 'Cloudflare', 'cloudflare', '/assets/logos/cloudflare.svg', 'tool', '#F38020'),
('tech-webassembly', 'WebAssembly', 'webassembly', '/assets/logos/webassembly.svg', 'tool', '#654FF0');

-- Seed curated demonstration collection (clearly labeled as demonstration fixtures)
INSERT OR IGNORE INTO collections (id, museum_id, name, description, created_at) VALUES
('col-rust', 'default', 'Rust Projects', 'Systems programming, WebAssembly, and high-reliability Rust software.', '2026-12-22T00:00:00Z'),
('col-web', 'default', 'Web Applications', 'Modern web frameworks, reactive interfaces, and edge platforms.', '2026-12-22T00:00:00Z'),
('col-python', 'default', 'Python Tools', 'High-throughput APIs and expressive Python ecosystems.', '2026-12-22T00:00:00Z'),
('col-oss', 'default', 'Open Source', 'Foundational open-source repositories exhibited in the demonstration wing.', '2026-12-22T00:00:00Z');

INSERT OR IGNORE INTO projects (
    id, github_id, owner, name, description, repository_url, homepage_url,
    primary_language, languages_json, topics_json, license, default_branch,
    stars, forks, readme, is_demo, demo_source_note,
    repo_created_at, repo_updated_at, last_synced_at, created_at
) VALUES
(
    'demo-rust',
    724712,
    'rust-lang',
    'rust',
    'Empowering everyone to build reliable and efficient software.',
    'https://github.com/rust-lang/rust',
    'https://www.rust-lang.org',
    'Rust',
    '{"Rust": 94, "Python": 3, "C++": 2, "JavaScript": 1}',
    '["rust", "compiler", "language", "systems-programming"]',
    'MIT OR Apache-2.0',
    'master',
    102000,
    13100,
    '# The Rust Programming Language\n\nThis is the main source code repository for Rust. It contains the compiler, standard library, and documentation.\n\n## Why Rust?\n- Performance: blazingly fast and memory-efficient with no runtime or garbage collector.\n- Reliability: rich type system and ownership model guarantee memory-safety and thread-safety.\n- Productivity: great documentation, a friendly compiler, and integrated tooling with `cargo`.\n\n*Note: Demonstration fixture. Use Sync Metadata to fetch live GitHub figures.*',
    1,
    'Demonstration fixture — use Sync Metadata to fetch live GitHub statistics',
    '2010-06-16T20:39:03Z',
    '2026-12-20T00:00:00Z',
    '2026-12-22T00:00:00Z',
    '2026-12-22T00:00:00Z'
),
(
    'demo-leptos',
    521451580,
    'leptos-rs',
    'leptos',
    'Build fast web applications with Rust.',
    'https://github.com/leptos-rs/leptos',
    'https://leptos.dev',
    'Rust',
    '{"Rust": 97, "CSS": 2, "HTML": 1}',
    '["rust", "leptos", "wasm", "webassembly", "frontend"]',
    'MIT',
    'main',
    17800,
    720,
    '# Leptos\n\nLeptos is a full-stack, isomorphic Rust web framework leveraging fine-grained reactivity to build declarative user interfaces.\n\n## Highlights\n- Fine-grained reactive signals without virtual DOM overhead.\n- Compiles cleanly to WebAssembly (`wasm32-unknown-unknown`).\n- First-class ergonomic Rust components.\n\n*Note: Demonstration fixture. Use Sync Metadata to fetch live GitHub figures.*',
    1,
    'Demonstration fixture — use Sync Metadata to fetch live GitHub statistics',
    '2022-08-05T02:23:18Z',
    '2026-12-19T00:00:00Z',
    '2026-12-22T00:00:00Z',
    '2026-12-22T00:00:00Z'
),
(
    'demo-workers-rs',
    393218995,
    'cloudflare',
    'workers-rs',
    'Write Cloudflare Workers in 100% Rust via WebAssembly.',
    'https://github.com/cloudflare/workers-rs',
    'https://workers.cloudflare.com',
    'Rust',
    '{"Rust": 93, "TypeScript": 5, "JavaScript": 2}',
    '["rust", "cloudflare", "cloudflare-workers", "webassembly", "serverless"]',
    'Apache-2.0',
    'main',
    3600,
    430,
    '# workers-rs\n\nErgonomic Rust bindings to the Cloudflare Workers runtime, including D1, R2, KV, Durable Objects, and Fetch APIs.\n\n## Capabilities\n- Zero cold-start WebAssembly execution at the edge.\n- Native D1 SQLite bindings with parameterized queries.\n- Seamless integration with Wrangler.\n\n*Note: Demonstration fixture. Use Sync Metadata to fetch live GitHub figures.*',
    1,
    'Demonstration fixture — use Sync Metadata to fetch live GitHub statistics',
    '2021-08-06T00:14:21Z',
    '2026-12-18T00:00:00Z',
    '2026-12-22T00:00:00Z',
    '2026-12-22T00:00:00Z'
),
(
    'demo-axum',
    376450975,
    'tokio-rs',
    'axum',
    'Ergonomic and modular web framework built with Tokio, Tower, and Hyper.',
    'https://github.com/tokio-rs/axum',
    'https://docs.rs/axum',
    'Rust',
    '{"Rust": 99, "Shell": 1}',
    '["rust", "axum", "http", "async", "web"]',
    'MIT',
    'main',
    21200,
    1150,
    '# Axum\n\nAxum focuses on ergonomics and modularity for Rust HTTP services.\n\n## Design\n- Macro-free routing API.\n- Declarative request extractors.\n- Deep Tower middleware ecosystem.\n\n*Note: Demonstration fixture. Use Sync Metadata to fetch live GitHub figures.*',
    1,
    'Demonstration fixture — use Sync Metadata to fetch live GitHub statistics',
    '2021-06-13T08:11:36Z',
    '2026-12-17T00:00:00Z',
    '2026-12-22T00:00:00Z',
    '2026-12-22T00:00:00Z'
),
(
    'demo-fastapi',
    160919119,
    'fastapi',
    'fastapi',
    'FastAPI framework, high performance, easy to learn, fast to code, ready for production.',
    'https://github.com/fastapi/fastapi',
    'https://fastapi.tiangolo.com',
    'Python',
    '{"Python": 98, "Shell": 2}',
    '["python", "fastapi", "openapi", "api", "async"]',
    'MIT',
    'master',
    82000,
    7000,
    '# FastAPI\n\nModern, fast web framework for building APIs with Python standard type hints.\n\n## Features\n- Automatic OpenAPI and JSON Schema generation.\n- High performance powered by Starlette and Pydantic.\n- Intuitive dependency injection.\n\n*Note: Demonstration fixture. Use Sync Metadata to fetch live GitHub figures.*',
    1,
    'Demonstration fixture — use Sync Metadata to fetch live GitHub statistics',
    '2018-12-08T08:21:47Z',
    '2026-12-16T00:00:00Z',
    '2026-12-22T00:00:00Z',
    '2026-12-22T00:00:00Z'
),
(
    'demo-typescript',
    20929025,
    'microsoft',
    'TypeScript',
    'TypeScript is a superset of JavaScript that compiles to clean JavaScript output.',
    'https://github.com/microsoft/TypeScript',
    'https://www.typescriptlang.org',
    'TypeScript',
    '{"TypeScript": 99, "JavaScript": 1}',
    '["typescript", "javascript", "compiler", "language"]',
    'Apache-2.0',
    'main',
    103000,
    12700,
    '# TypeScript\n\nTypeScript is a language for application-scale JavaScript adding optional static types.\n\n*Note: Demonstration fixture. Use Sync Metadata to fetch live GitHub figures.*',
    1,
    'Demonstration fixture — use Sync Metadata to fetch live GitHub statistics',
    '2014-06-17T15:28:39Z',
    '2026-12-15T00:00:00Z',
    '2026-12-22T00:00:00Z',
    '2026-12-22T00:00:00Z'
),
(
    'demo-react',
    10270250,
    'facebook',
    'react',
    'The library for web and native user interfaces.',
    'https://github.com/facebook/react',
    'https://react.dev',
    'JavaScript',
    '{"JavaScript": 94, "TypeScript": 4, "HTML": 2}',
    '["react", "javascript", "ui", "frontend"]',
    'MIT',
    'main',
    233000,
    47900,
    '# React\n\nReact is a declarative, component-based library for building user interfaces across web and native platforms.\n\n*Note: Demonstration fixture. Use Sync Metadata to fetch live GitHub figures.*',
    1,
    'Demonstration fixture — use Sync Metadata to fetch live GitHub statistics',
    '2013-05-24T16:15:54Z',
    '2026-12-14T00:00:00Z',
    '2026-12-22T00:00:00Z',
    '2026-12-22T00:00:00Z'
),
(
    'demo-go',
    23096959,
    'golang',
    'go',
    'The Go programming language.',
    'https://github.com/golang/go',
    'https://go.dev',
    'Go',
    '{"Go": 96, "Assembly": 2, "C": 2}',
    '["go", "language", "compiler", "concurrency"]',
    'BSD-3-Clause',
    'master',
    126000,
    17900,
    '# The Go Programming Language\n\nGo is an open source programming language that makes it simple to build secure, scalable systems.\n\n*Note: Demonstration fixture. Use Sync Metadata to fetch live GitHub figures.*',
    1,
    'Demonstration fixture — use Sync Metadata to fetch live GitHub statistics',
    '2014-08-19T04:33:40Z',
    '2026-12-13T00:00:00Z',
    '2026-12-22T00:00:00Z',
    '2026-12-22T00:00:00Z'
);

-- Map demo projects to canonical technologies
INSERT OR IGNORE INTO project_technologies (project_id, technology_id) VALUES
('demo-rust', 'tech-rust'),
('demo-rust', 'tech-webassembly'),
('demo-leptos', 'tech-rust'),
('demo-leptos', 'tech-leptos'),
('demo-leptos', 'tech-webassembly'),
('demo-workers-rs', 'tech-rust'),
('demo-workers-rs', 'tech-cloudflare'),
('demo-workers-rs', 'tech-webassembly'),
('demo-workers-rs', 'tech-sqlite'),
('demo-axum', 'tech-rust'),
('demo-axum', 'tech-axum'),
('demo-fastapi', 'tech-python'),
('demo-fastapi', 'tech-fastapi'),
('demo-typescript', 'tech-typescript'),
('demo-typescript', 'tech-javascript'),
('demo-react', 'tech-javascript'),
('demo-react', 'tech-react'),
('demo-go', 'tech-go');

-- Map demo projects to collections (single project record can belong to multiple collections)
INSERT OR IGNORE INTO collection_projects (collection_id, project_id, position) VALUES
('col-rust', 'demo-rust', 0),
('col-rust', 'demo-leptos', 1),
('col-rust', 'demo-workers-rs', 2),
('col-rust', 'demo-axum', 3),
('col-web', 'demo-leptos', 0),
('col-web', 'demo-workers-rs', 1),
('col-web', 'demo-react', 2),
('col-web', 'demo-typescript', 3),
('col-python', 'demo-fastapi', 0),
('col-oss', 'demo-rust', 0),
('col-oss', 'demo-go', 1),
('col-oss', 'demo-typescript', 2),
('col-oss', 'demo-react', 3);

-- Place demonstration exhibits into rooms (Rust is centerpiece in Main Hall)
INSERT OR IGNORE INTO exhibits (id, museum_id, project_id, room, pedestal_type, position, featured) VALUES
('ex-rust', 'default', 'demo-rust', 'main-hall', 'brushed-bronze', 0, 1),
('ex-leptos', 'default', 'demo-leptos', 'main-hall', 'glass-vitrine', 1, 1),
('ex-workers', 'default', 'demo-workers-rs', 'main-hall', 'obsidian', 2, 1),
('ex-go', 'default', 'demo-go', 'language-gallery', 'marble', 0, 0),
('ex-typescript', 'default', 'demo-typescript', 'language-gallery', 'obsidian', 1, 0),
('ex-fastapi', 'default', 'demo-fastapi', 'framework-hall', 'glass-vitrine', 0, 1),
('ex-axum', 'default', 'demo-axum', 'framework-hall', 'brushed-bronze', 1, 0),
('ex-react', 'default', 'demo-react', 'framework-hall', 'marble', 2, 0);
