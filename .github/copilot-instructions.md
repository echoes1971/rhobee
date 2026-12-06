# ρBee Repository Instructions

## Repository overview

ρBee is a headless CMS with a Go REST API and database layer (`be/`), a React single-page app (`fe/`), and two independent clients: a Go CLI (`client/`) and an early-stage Rust TUI REST client (`tui/`). `tests/` contains Playwright API/browser tests and k6 load tests. Docker Compose starts the services; Nginx is the public entry point.

The backend and Go CLI are separate Go modules (`be/go.mod` and `client/go.mod`); run their commands from their respective directories. The Rust client is a standalone Cargo crate under `tui/`.

## Build and run

### Docker

Development stack with hot reload:

```sh
docker compose -p rprj-ng-dev -f docker-compose.dev.yml up --build
```

Development ports: Nginx `8081`, React dev server `3000`, Go API/Swagger `1971`, MariaDB `3306`. Production-style stack listens on `8080`:

```sh
docker compose -f docker-compose.yml up --build
docker compose -f docker-compose.yml logs -f
```

### Backend

The server loads `config.json` by default or accepts a config path as its first argument. From `be/`:

```sh
go build .
go run . config_dev.json
ENABLE_SWAGGER=true go run . config_dev.json
```

For local database-backed tests, use the SQLite config:

```sh
cd be
go test ./api ./dblayer -args -config ../config_test_sqlite.json
go test ./api -run '^TestLoginHandler$' -args -config ../config_test_sqlite.json
go test ./dblayer -run '^TestCRUDDBObject$' -args -config ../config_test_sqlite.json
```

Test `TestMain` functions initialize and close their configured database. The MySQL/PostgreSQL test configs require those database services. Config paths above are relative to each test package's working directory.

### Frontend

```sh
cd fe
npm ci --legacy-peer-deps
npm start
npm run build
CI=true npm test -- --watchAll=false
CI=true npm test -- --watchAll=false src/App.test.js
```

There is no standalone frontend lint script; the Create React App build runs its configured checks. Use `CI=true npm run build` when build warnings should fail the command.

Runtime config is injected through `window.env` and build-time environment variables. When adding a variable used by `src/app.cfg.js`, also update `public/env-config.js` and `docker-entrypoint.sh`.

### Go CLI

```sh
cd client
go build -o rhobee .
go test ./...
```

### Rust TUI

```sh
cd tui
cargo fmt --check
cargo build --release
cargo test
cargo run
```

Set `RHOBEE_URL` to select the API root. Direct backend URLs use `http://localhost:1971`; a proxy URL may include `/api`, e.g. `RHOBEE_URL=http://localhost:8080/api cargo run`.

### Playwright

Start the application first, usually with Docker Compose. From `tests/`:

```sh
npm ci
npx playwright test
npx playwright test specs/api/login.spec.ts
npx playwright test specs/ui/login.spec.ts
```

Playwright defaults to `http://localhost:8080`. Set `BASE_URL` for another stack and `API_BASE_URL` for API tests; for example, dev mode uses `BASE_URL=http://localhost:8081` through Nginx or `http://localhost:3000` for the frontend directly, and `API_BASE_URL=http://localhost:1971`.

### k6

Start the backend with SQLite (`cd be && go run . config_test_sqlite.json`), then from the repository root run the ping test in Docker on Linux:

```sh
docker run --rm --network host \
  -v "$PWD/tests/k6:/work:ro" -w /work \
  -e BASE_URL=http://localhost:1971 \
  grafana/k6:latest run ping.js
```

Set `BASE_URL=http://localhost:8080/api` to test through Nginx. The script accepts `K6_VUS`, `RAMP_UP`, `HOLD`, `RAMP_DOWN`, and `SLEEP_SECONDS`; pass values to the container with `-e`, such as `-e K6_VUS=25 -e HOLD=3m`.

## Architecture and conventions

### Backend and database

- `be/main.go` loads config, applies environment overrides, initializes the database/entity factory/schema/seed data and API globals, registers Gorilla Mux routes, then starts the server.
- API handlers live in `be/api/`; database access is centralized through `dblayer.DBRepository`. Authenticated handlers should derive `DBContext` from JWT claims and use repository methods rather than direct SQL.
- Entities are polymorphic prototypes registered in `dblayer.InitDBLayer` through `DBEFactory.Register`. Constructors define class/table names, columns, keys, and foreign keys. Add a content type in the appropriate `schema_*.go` file and register it in `dblayer/dblayer.go`.
- `DBObject` is the shared base for owner/group/public permissions and parent-child relationships. Entity lifecycle hooks (`beforeInsert`, `afterInsert`, `beforeUpdate`, `afterUpdate`, `beforeDelete`, `afterDelete`) hold entity-specific behavior; deletes are soft by default.
- Object IDs are 16-character hex strings; API input may use an 18-character dashed form. Permissions use the nine-character owner/group/other format, e.g. `rwxr-x---`; preserve `DBContext` group checks and parent inheritance.
- SQL must remain portable across MySQL, PostgreSQL, and SQLite. Use repository placeholder handling and existing engine-specific branches. PostgreSQL uses table inheritance for DBObject subclasses.
- `db/*.sql` provides sorted MariaDB initialization scripts; runtime schema changes also go through `dblayer.EnsureDBSchema` and entity definitions.
- API responses and errors follow existing response structs/maps and `RespondSimpleError`/`Err*` helpers. Uploads use multipart requests; file storage paths are based on configured root and files directories.

### Frontend and plugins

- `fe/src/App.js` is the route/access root. `sitenavigation_utils.js` contains token/role helpers; the shared Axios client in `fe/src/axios.js` adds bearer tokens and handles expired sessions.
- Frontend entity modules in `fe/src/dbobjects/` mirror backend entity types. Keep entity-specific view/edit/list behavior in the matching module; shared navigation/content behavior belongs in the existing shared components.
- UI strings belong in `fe/src/locales/{en,it,de,fr}/translation.json` and errors in the corresponding `errors.json`.
- Plugins live in `fe/src/plugins/<plugin-name>/`. A plugin is auto-discovered when its `Register.js` exports a registration function; register routes, menu items, components, icons, translations, and group restrictions there. Register corresponding backend entities in `dblayer.InitDBLayer`.

### Rust TUI

- `tui/` is a standalone REST client; do not share database files or Go packages with the server or Go CLI. It reads `~/.config/rhobee/rhobee.json` (`url`, `home_obj_id`) and `RHOBEE_URL` overrides the configured URL.
- Keep HTTP transport and typed response parsing in the API module and terminal state/rendering in the TUI layer.
- Arbitrary file transfers must preserve bytes: use multipart uploads and stream downloads to disk, not JSON/base64 or whole-file buffering.
- Do not print passwords or bearer tokens. The current MVP keeps the token in memory; see `tui/PLAN.md` for planned capabilities.

### Tests and style

- Backend Go tests require their package `TestMain` setup and a database config; SQLite is the local default for database-backed test runs.
- The Playwright project is separate from the React package and is configured in `tests/playwright.config.ts`.
- Format Go with `gofmt`; use the React build for configured frontend lint checks. Follow the project’s conventional commit prefixes (`feat:`, `fix:`, `docs:`).

## Product context

The Rust TUI is an in-progress companion client; its scope and milestones are tracked in `tui/PLAN.md`. Keep it REST-only and support arbitrary binary file transfers as planned. Improve the existing React app’s responsive/mobile usability without removing required edit fields. Discuss trade-offs before introducing a second web frontend or duplicating UI behavior.
