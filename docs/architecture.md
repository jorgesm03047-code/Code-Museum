# Architecture

Code Museum is organized as a Rust Cargo workspace targeting WebAssembly for both the browser frontend and the Cloudflare Workers edge backend, paired with a compact, modular Three.js graphics layer.

## Workspace Layout

- `crates/domain` — Pure Rust domain rules with zero browser/Worker runtime dependencies:
  - Strict GitHub HTTPS URL parsing and SSRF prevention (`parse_github_url`, `validate_safe_external_url`).
  - Canonical registry of 30 technologies (13 languages + 17 frameworks/tools) and technology detection (`detect_technologies`, `suggest_room`).
  - Safe Markdown sanitization and HTML rendering (`sanitize_readme`, `render_safe_markdown_html`) that strips raw HTML tags from repository READMEs.
  - Museum room, pedestal, theme, and sort-order types.
- `crates/shared` — Serde-serializable v1 API contracts shared across the Worker and the Leptos frontend.
- `crates/worker` — Cloudflare Worker written in Rust (`worker` 0.9.0 with `d1` feature):
  - Versioned REST API under `/api/v1` plus `/health`.
  - GitHub REST API client fetching public repository metadata, languages, and base64 READMEs using fixed `api.github.com` endpoints.
  - Parameterized D1 SQL queries (`db.rs`) with UTC ISO-8601 timestamps.
  - Constant-time Bearer token verification (`MUSEUM_ADMIN_TOKEN`) protecting museum, exhibit, and collection mutations; public editing is disabled when the secret is unset.
  - Static Assets fallback (`ASSETS` binding) with SPA routing and security response headers.
- `crates/web` — Leptos 0.8 CSR/WASM frontend:
  - Reactive state for room navigation, search/filter/sort (shared across 3D and 2D views), exhibit plaque drawer, shareable `/exhibit/:id` links, GitHub import modal, and protected Curator Editor.
  - Lazy-loads the Three.js bundle (`/graphics/code-museum-3d.js`) only when entering 3D mode and falls back automatically to the 2D Gallery if WebGL is unavailable.
- `graphics/` — Compact ES-module Three.js integration bundled with `esbuild`:
  - `scene/museumScene.js` — Architectural floor, walls, instanced fluted columns, instanced ceiling track fixtures, arches, portals, benches, geometric planters, glass vitrines, pedestals, plaques, raycasting, and visibility-aware render loop.
  - `scene/rooms.js` — Dynamic exhibit placement algorithm adapting to exhibit count per wing.
  - `controls/cameraController.js` — OrbitControls, smooth focus transitions, view presets, optional WASD First-Person walkthrough, and `prefers-reduced-motion` support.
  - `loaders/assetLoader.js` — Official SVG loader (`SVGLoader` extrusion for clean vector marks, high-res textured medallions for complex SVGs), cached textures, and procedural plaque/signage textures.

## Data Flow

1. Browser requests `/` or `/exhibit/:id` -> Cloudflare Static Assets serves the Leptos WASM app (SPA fallback).
2. Leptos fetches `GET /api/v1/museums/default` -> Worker queries D1 (`museums`, `exhibits`, `projects`, `technologies`, `collections`) and returns hydrated DTOs.
3. Leptos passes the active wing's exhibits to `window.CodeMuseum3D.mountMuseum(...)`, which loads official SVGs from `/assets/logos/*.svg` and builds the 3D gallery.
4. Importing a repository (`POST /api/v1/projects/import`) validates the URL in `domain`, fetches public data from GitHub REST API, persists into D1, and immediately displays the new pedestal in the museum.
