# rhobee-tui Plan

## Goal

Build a standalone Rust terminal client for the ρBee REST API. Keep UI, API transport, and data models separate so the client can evolve independently of the Go CLI and backend implementation.

## MVP (implemented)

- Authenticate against a configurable ρBee API base URL.
- Collect the password without echoing it and keep the JWT in memory for the session.
- Search DBObjects through the authenticated `/objects/search` endpoint.
- Display results in a keyboard-navigable list, including name, type, and ID.
- Show network and API errors in the interface.

## Follow-up milestones

1. Add object detail views and hierarchical folder navigation.
2. Add object operations (create, edit, soft-delete) where supported by the REST API.
3. Add arbitrary binary file upload and download:
   - Upload using the backend's multipart form endpoint; stream file bytes rather than loading large files into memory.
   - Download from `/files/{id}/download` directly to a user-selected path, preserving bytes exactly.
   - Handle progress, cancellation, existing destination files, server-provided filenames, and errors without leaving partial files behind.
   - Test with binary fixtures, including empty and larger files, and verify byte-for-byte round trips.
4. Consider optional named-instance and token persistence after the interactive flow is stable. Protect any saved credentials/tokens with restrictive file permissions.

## Design constraints

- Communicate only through the HTTP REST API; do not share database files or Go packages with the server or `client/`.
- Keep API calls in a dedicated module and pass typed responses to the TUI.
- Never JSON/base64 encode arbitrary file contents. Use multipart for uploads and stream downloads.
- Keep backend API-root behavior configurable: direct backend URLs such as `http://localhost:1971` and proxied roots such as `http://localhost:8080/api` are both useful.
- Avoid printing passwords or bearer tokens in status messages, logs, or diagnostics.

## Build and verification

From `tui/`:

```sh
cargo fmt --check
cargo test
cargo run
```

Run the backend against the SQLite test configuration for local API integration. Add tests for API request/response behavior and file-byte integrity as those milestones are implemented.
