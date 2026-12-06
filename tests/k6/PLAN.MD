# k6 Load-Test Plan

## Goal

Build a small, repeatable load-test suite that shows how the backend responds as concurrent request volume increases. Start with a low-risk health-check test, then add public and authenticated endpoints.

## Scope and sequence

1. **Ping baseline — implemented**
   - Call `GET /ping`.
   - Check HTTP 200 and the JSON response `{ "ping": "Pong" }`.
   - Run against the Go backend configured with SQLite.
   - The baseline is in `ping.js`; it has passed a short Docker-based run.
2. **Public content and navigation**
   - Exercise `GET /content/{id}` and `GET /nav/children/{id}`.
   - Make object/folder IDs configurable so the test can target known seeded data.
3. **Authenticated requests**
   - Log in with `POST /login`, then reuse the returned bearer token for a protected read-heavy request such as object search.
   - Take credentials from environment variables; never commit them.
4. **Broaden test profiles**
   - Keep a quick smoke profile for local checks.
   - Add a staged ramp-up, sustained-load, and ramp-down profile for capacity observations.
   - Compare runs against SQLite for a simple local baseline and the normal database configuration for realistic backend/database load.

## Initial load profile

The first sustained profile should start conservatively:

- 30 seconds ramping from 0 to 1 virtual user.
- 1 minute ramping to 10 virtual users.
- 3 minutes holding at 10 virtual users.
- 1 minute ramping to 25 virtual users.
- 3 minutes holding at 25 virtual users.
- 30 seconds ramping down to 0.

Tune the profile through environment variables rather than editing test source for each run. Keep an option for a short profile while developing or smoke-testing.

## Initial thresholds

- Failed HTTP requests: less than 1%.
- General request duration: p95 below 500 ms.
- Ping duration: p99 below 200 ms.
- Login duration, when added: p95 below 1 second.

Treat these as initial guardrails, not capacity guarantees. Record the target environment and profile when interpreting results.

## Running

For the local SQLite baseline, start the backend with `cd be && go run . config_test_sqlite.json`, then run k6 in Docker from the repository root as documented in `../README_TESTS.md`. On Linux, use Docker host networking to reach the backend on `localhost:1971`.
