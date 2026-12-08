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

1. **Object details and hierarchical folder navigation — implemented**
   - Fetch full objects through `/content/{id}` and display their fields.
   - Browse folder contents through `/nav/children/{id}`, descend into folders, and return to parent folders.
2. **Startup configuration — implemented**
   - Load `~/.config/rhobee/rhobee.json` with `url`, `home_obj_id`, and `language`.
   - Create the file when missing, defaulting to `url="http://localhost:1971/"`, `home_obj_id="-10"`, and `language="en"`.
   - `RHOBEE_URL` and `RHOBEE_LANGUAGE` override configured values; press `h` to open the configured home folder.
2.1 **Load and display the configured home object after login — implemented**
   - Fetch the configured object through `/content/{id}`. Display folder contents for folders and details for other object types.
   - Do not run a search automatically; if loading the home object fails, remain logged in and show the error on the search screen.
   - Open a folder from its details with `o`.
3. **Display folder index content and children — implemented**
   - Fetch children from `/nav/children/{folderId}` and localized index pages from `/nav/{folderId}/indexes`.
   - Select the index page using `language` from config or `RHOBEE_LANGUAGE`, display its HTML as terminal text, then show the children. The backend omits `DBPage` objects named `index` from the children response.
   - Default language: `en`.
3.1 **Arrow-key navigation — implemented**
   - Right opens a selected folder or displays a selected object's content.
   - Left returns to the parent folder, or back to the prior list from details.
3.2 **Read-only object rendering — implemented**
   - Display descriptions as plain multiline text for all types.
   - DBPage and DBNews show the name as a styled H1, the description when present, then rendered HTML.
   - DBNote shows the name as a styled H1 followed by its description.
   - HTML emphasis and links use terminal styles instead of exposing Markdown markers.
3.3 **Two-character language setting — implemented**
   - Use a two-character `language` value in `rhobee.json` and `RHOBEE_LANGUAGE` (e.g. `en`, `it`, `fr`, or `de`); default to `en`.
   - When selecting a folder index, compare only the first two characters of the requested and index languages. Existing locale values such as `en_us` are normalized to `en`.
4. Study how to display objects analyzing the react interface in the fe/ folder.
6. Add object operations (create, edit, soft-delete) where supported by the REST API.
7. Add arbitrary binary file upload and download:
   - Upload using the backend's multipart form endpoint; stream file bytes rather than loading large files into memory.
   - Download from `/files/{id}/download` directly to a user-selected path, preserving bytes exactly.
   - Handle progress, cancellation, existing destination files, server-provided filenames, and errors without leaving partial files behind.
   - Test with binary fixtures, including empty and larger files, and verify byte-for-byte round trips.
8. Consider optional named-instance and token persistence after the interactive flow is stable. Protect any saved credentials/tokens with restrictive file permissions.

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
