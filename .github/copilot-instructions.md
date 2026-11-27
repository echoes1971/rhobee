# Repository overview

rhoBee is a three-part headless CMS:

- `be/` is the Go REST API and database layer.
- `fe/` is a Create React App frontend using React 19, React Router, Bootstrap, i18next, and Axios.
- `client/` is a separate Go CLI module.
- `tests/` contains Playwright API and browser tests.
- `docker-compose*.yml` start Nginx, frontend, backend, and MariaDB. Nginx is the public entry point in Docker.

The backend and CLI are separate Go modules (`be/go.mod` and `client/go.mod`) and must be built/tested from their own directories. The repository root is not a Go module.

# Build and run

## Full development environment

```bash
docker compose -p rprj-ng-dev -f docker-compose.dev.yml up --build
```

Development ports are `8081` through Nginx, `3000` for the React dev server, `1971` for the API/Swagger UI, and `3306` for MariaDB.

Production-style containers:

```bash
docker compose -f docker-compose.yml up -d
docker compose -f docker-compose.yml logs -f
```

The production proxy listens on `8080`; the backend is exposed internally on `1971`, and database files are in the `mysql_data` volume.

## Backend

The backend uses a JSON config as its first positional argument and defaults to `config.json` if none is supplied:

```bash
cd be
go run main.go config_dev.json
go build .
```

For Swagger:

```bash
cd be
~/go/bin/swag init -g main.go
ENABLE_SWAGGER=true go run main.go config_dev.json
```

`config_dev.json` is intended for Docker and uses the `db` hostname. The test configs use `sqlite3`, PostgreSQL, or MySQL and live in `be/config_test_*.json`.

## Frontend

```bash
cd fe
npm install
npm start
npm run build
```

Frontend runtime configuration is injected through `window.env` and build-time environment variables. When adding a variable used by `src/app.cfg.js`, add it to `public/env-config.js` and `docker-entrypoint.sh` so Docker runtime replacement works.

## CLI

```bash
cd client
go mod download
go build -o rhobee .
go test ./...
```

# Tests

## Backend Go tests

Run the backend suite from `be/`:

```bash
cd be
go test ./...
```

Database package tests require a test config:

```bash
cd be
go test ./dblayer --config ../config_test_sqlite.json
go test ./dblayer --config ../config_test_postgresql.json
go test ./dblayer --config ../config_test_mysql.json
```

Run one test:

```bash
cd be
go test ./dblayer -run TestEnsureDBSchema -config ../config_test_sqlite.json
go test ./api -run TestLoginHandler -config ../config_test_sqlite.json
```

Test package `TestMain` functions initialize and tear down the configured database and create temporary test data. SQLite is the simplest local database-backed test target.

## Frontend tests

```bash
cd fe
CI=true npm test -- --watchAll=false
CI=true npm test -- --watchAll=false src/App.test.js
```

There is no separate npm lint script. The Create React App build runs its configured lint checks; use `CI=true npm run build` when warnings must fail the check.

## Playwright tests

Start the application first, normally through `docker-compose.dev.yml` or the production compose stack.

```bash
cd tests
npm install
BASE_URL=http://localhost:8081 npm test
npx playwright test specs/api/login.spec.ts
npx playwright test specs/ui/login.spec.ts
BASE_URL=http://localhost:8081 npm run test:api
BASE_URL=http://localhost:8081 npm run test:ui-tests
npm run test:debug
```

Playwright defaults to `http://localhost:8080`. Set `BASE_URL` for another stack and `API_BASE_URL` for API tests. Its config starts a local server only when `CI` and `SKIP_WEB_SERVER` are unset.

# Architecture and extension conventions

## Backend initialization

`be/main.go` owns startup: load config, apply environment overrides, initialize `dblayer`, ensure the schema and seed data, initialize API globals, register mux routes, and start the HTTP server.

Database access is centralized through `dblayer.DBRepository`. API handlers normally create a `DBRepository` with the JWT-derived `DBContext` and obtain entities through `GetInstanceByTableName` or `GetInstanceByClassName`; prefer the repository methods over direct SQL in handlers.

Database entities are polymorphic and registered in `dblayer.InitDBLayer` through `DBEFactory.Register`. Entity constructors define the class name, table name, columns, keys, and foreign keys. Add a new CMS/contact content type by implementing it in the appropriate `schema_*.go` file and registering its constructor in `dblayer/dblayer.go`; class names are used for lightweight object resolution and table names for storage.

The database layer supports MySQL, PostgreSQL, and SQLite. SQL generation in `dblayer/dblayer.go` and repository placeholder handling contain engine-specific branches, so changes to schema or query construction must preserve all three engines. PostgreSQL also uses table inheritance for DBObject subclasses.

## Frontend data model

`fe/src/App.js` is the route and access-control root. Protected routes check the JWT helpers in `sitenavigation_utils.js`, while `fe/src/axios.js` attaches `Bearer` tokens and redirects expired sessions to `/login`.

Frontend object types mirror backend entity types: generic object behavior is in `dbobjects/DBObject.js`, and specialized content modules are `DBPage.js`, `DBNews.js`, `DBFile.js`, and so on. Keep CRUD/list/view behavior in the matching `DB*.js` module rather than in generic page components.

The API endpoint is provided by `app_cfg.endpoint`; do not add component-local base URLs. UI copy belongs in `fe/src/locales/{en,it,de,fr}/translation.json` and error copy in the corresponding `errors.json`.

## Plugin system

Plugins live in `fe/src/plugins/<plugin-name>/` and are auto-discovered only when `<plugin-name>/Register.js` exports a registration function. `Register.js` calls `registerPlugin` and may supply routes, menu items, view/edit components, icon mappings, translations, group restrictions, and lifecycle hooks.

Do not add a plugin registry import to `App.js` manually; the plugin index discovers `Register.js` files with `require.context`.

## IDs, permissions, and database naming

Most persistent object IDs are 16-character hex IDs generated by the backend. The database layer carries permissions and owner/group metadata on DBObjects; preserve the existing Unix-like `permissions` strings and the `DBContext` group checks.

The table prefix is configurable, and `TablePrefix` is normalized for the runtime DB schema name. The SQL initial seed is `db/00_initial.sql`; runtime schema updates also go through `dblayer.EnsureDBSchema` and entity definitions.

# Product direction

Keep these as future product context; they are not a request to start implementation without a specific task:

- A Rust TUI client is a planned companion to the React app, with login, search, document creation, and file upload/download. Reuse the backend API and existing object/auth conventions where practical.
- Improve the React app's responsive, reactive feel and usability, especially on mobile. Document edit screens expose many required parameters; make their presentation less cluttered on small screens without assuming fields can be removed.
- Whether mobile usability warrants a separate web app is undecided. Discuss the trade-offs before introducing a second frontend or duplicating UI behavior.
