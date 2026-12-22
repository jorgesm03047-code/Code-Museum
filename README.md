# Code Museum

**A museum of code.**

Code Museum is an interactive 3D digital museum where developers transform public GitHub repositories into curated architectural exhibitions. Built with Rust (Leptos + WebAssembly + `workers-rs`), Three.js, and Cloudflare Workers + D1.

## Implemented Features

- **Interactive 3D Architectural Museum**: Navigable dark-stone gallery with columns, arches, ceiling lighting, benches, geometric planters, illuminated pedestals (`obsidian`, `marble`, `brushed-bronze`, `glass-vitrine`), glass vitrines, and museum nameplates.
- **Official Technology Logos (30)**: Real SVG marks for 13 languages (`Rust`, `Python`, `JavaScript`, `TypeScript`, `Java`, `C`, `C++`, `C#`, `Go`, `Kotlin`, `Swift`, `PHP`, `Ruby`) and 17 frameworks/tools (`React`, `Vue`, `Angular`, `Next.js`, `Svelte`, `Leptos`, `Axum`, `FastAPI`, `Django`, `Node.js`, `Docker`, `Git`, `GitHub`, `PostgreSQL`, `SQLite`, `Cloudflare`, `WebAssembly`), rendered as 3D extrusions or high-resolution museum medallions.
- **Camera & Walkthrough Controls**: Smooth `OrbitControls`, Overview / Exhibit view presets, camera reset, optional First-Person walkthrough (`WASD` / Arrows), graphics quality tiers (`Low`, `Medium`, `High`), visibility-aware render pausing, and `prefers-reduced-motion` support.
- **Thematic Gallery Wings**: Main Hall (with Rust centerpiece), Language Gallery, Framework Hall, Featured Collection, and Experimental Wing.
- **Live GitHub Repository Import & Sync**: Paste any public `https://github.com/owner/repository` URL to fetch live metadata, language distribution, topics, license, and sanitized README via the GitHub REST API and persist it in Cloudflare D1.
- **Museum Exhibition Plaques & Shareable Routes**: Click any pedestal or visit `/exhibit/<id>` to inspect stars, forks, license, technologies, sanitized README, GitHub/demo links, and trigger live metadata sync.
- **Accessible 2D Gallery Fallback**: Full catalog mode that works without WebGL and on low-powered devices, sharing search, filters, collections, and sorting with the 3D view.
- **Protected Curator Editor**: Customize museum name, description, curated accent palette, exhibit wing/pedestal assignment, and collections when `MUSEUM_ADMIN_TOKEN` is configured; safely disabled publicly when unset.

## Tech Stack

- **Language**: Rust (Cargo workspace: `domain`, `shared`, `worker`, `web`)
- **Frontend**: Leptos 0.8 (`csr`), WebAssembly (`wasm32-unknown-unknown`), Trunk, custom CSS
- **3D Engine**: Three.js (`esbuild` ESM bundle, lazy-loaded via a minimal JS bridge)
- **Backend**: Cloudflare Workers (`worker` 0.9.0 / `worker-build` 0.9.0)
- **Database**: Cloudflare D1 (SQLite at the edge with parameterized queries)
- **Static Delivery**: Cloudflare Workers Static Assets with SPA fallback

## Architecture

See [docs/architecture.md](docs/architecture.md) for the full workspace breakdown and data flow.

```text
├── Cargo.toml
├── wrangler.toml
├── package.json
├── migrations/0001_initial_schema.sql
├── crates/
│   ├── domain/      # Validation, SSRF guard, technology detection, safe Markdown
│   ├── shared/      # Versioned v1 API DTOs
│   ├── worker/      # Cloudflare Worker REST API + D1 + GitHub client
│   └── web/         # Leptos WASM UI + 3D bridge
├── graphics/        # Modular Three.js scene, rooms, camera controls, SVG loader
├── assets/          # Original Code Museum brand SVGs & 30 official tech SVGs
└── docs/            # Architecture, deployment, and logo attributions
```

## API Overview (`/api/v1`)

| Method | Endpoint | Description |
| --- | --- | --- |
| `GET` | `/health` | Worker & D1 health status |
| `GET` | `/api/v1/museums/:id` | Museum metadata, exhibits, collections, technologies |
| `PATCH` | `/api/v1/museums/:id` | Update museum settings *(requires `MUSEUM_ADMIN_TOKEN`)* |
| `GET` | `/api/v1/museums/:id/exhibits` | List exhibits for a museum |
| `PATCH` | `/api/v1/exhibits/:id` | Update exhibit wing, pedestal, featured flag *(protected)* |
| `GET` | `/api/v1/projects` | List/search/filter/sort projects |
| `POST` | `/api/v1/projects/import` | Import a public GitHub repository into D1 |
| `GET` | `/api/v1/projects/:id` | Get single project details |
| `POST` | `/api/v1/projects/:id/sync` | Re-sync live metadata from GitHub |
| `GET` | `/api/v1/collections` | List collections |
| `POST` | `/api/v1/collections` | Create a collection *(protected)* |
| `PATCH` | `/api/v1/collections/:id` | Rename/update a collection *(protected)* |
| `POST` | `/api/v1/collections/:id/projects` | Add a project to a collection *(protected)* |
| `DELETE` | `/api/v1/collections/:id/projects/:project_id` | Remove a project from a collection *(protected)* |

## Local Development

```bash
# 1. Install JS dependencies (Three.js, esbuild, Wrangler)
npm install

# 2. Apply local D1 schema & demonstration seed
npm run d1:migrate:local

# 3. Build 3D graphics, Leptos WASM frontend, and Rust Worker
npm run build

# 4. Run full stack locally with Wrangler (Worker + D1 + Static Assets)
npm run dev:worker
```

## Testing

```bash
cargo fmt --all -- --check
cargo test -p code-museum-domain -p code-museum-shared
cargo clippy -p code-museum-domain -p code-museum-shared --all-targets
npm run build
```

## Logo Credits & Attributions

All 30 official technology SVGs and original brand assets are documented with source, license, and acquisition date in [docs/assets.md](docs/assets.md).

## Deployment

See [docs/deployment.md](docs/deployment.md) for D1 provisioning, remote migrations, secrets, and `wrangler deploy`.

## Limitations & Roadmap

- Seeded demonstration exhibits are explicitly labeled as demonstration fixtures until refreshed via **Sync GitHub**.
- Public Curator Editor writes remain locked until `MUSEUM_ADMIN_TOKEN` is provisioned as a Cloudflare Worker secret.
- Future enhancements: custom glTF exhibit uploads via Cloudflare R2, multi-curator OAuth login, and spatial audio ambience.
