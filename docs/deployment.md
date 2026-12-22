# Deployment & Cloudflare Configuration

Code Museum deploys as a single Cloudflare Worker that serves both the Rust API (`/api/v1/*`, `/health`) and the compiled Leptos + Three.js static assets (`./dist`), backed by Cloudflare D1.

## Prerequisites

- Rust (`stable`) with `wasm32-unknown-unknown` target
- `trunk` (`cargo install --locked trunk`)
- `worker-build` (`cargo install --locked worker-build`)
- Node.js 22+ and npm (`npm install`)
- Authenticated Wrangler CLI (`npx wrangler login` or `CLOUDFLARE_API_TOKEN`)

## 1. Create the D1 Database

```bash
npx wrangler d1 create code-museum-db
```

Copy the returned `database_id` into `wrangler.toml` under `[[d1_databases]]`.

## 2. Apply D1 Migrations

Local development database:

```bash
npm run d1:migrate:local
```

Remote production database:

```bash
npm run d1:migrate:remote
```

## 3. Configure Secrets (Optional / Recommended)

Never store tokens in Git or `wrangler.toml`. Use Wrangler secrets:

```bash
# Optional: raises GitHub REST API rate limit for public repository imports
npx wrangler secret put GITHUB_TOKEN

# Optional: enables protected Curator Editor endpoints (PATCH museum/exhibits, POST/PATCH collections)
# When unset, public write access to museum customization is disabled (HTTP 403).
npx wrangler secret put MUSEUM_ADMIN_TOKEN
```

## 4. Build and Deploy

```bash
npm run build
npx wrangler deploy
```

## 5. Post-Deployment Verification

```bash
curl -s https://<your-worker-subdomain>.workers.dev/health
curl -s https://<your-worker-subdomain>.workers.dev/api/v1/museums/default | head -c 300
```

Open the Worker URL in a browser to verify:
- The 3D museum renders with official SVG logos on illuminated pedestals.
- Clicking a pedestal transitions the camera and opens the exhibition plaque.
- Switching to `Gallery 2D` renders the accessible catalog without WebGL.
- Importing a public GitHub URL persists across page reloads.
