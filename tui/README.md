# rhobee-tui

A standalone Rust terminal client for the ρBee REST API. The current version supports login, object search and details, and hierarchical folder browsing with localized folder index content.

## Build and test

From this directory:

```sh
cargo build --release
cargo test
```

## Run

Start the backend, then launch the client:

```sh
cargo run
```

On first start, the client creates `~/.config/rhobee/rhobee.json` with defaults:

```json
{
  "url": "http://localhost:1971/",
  "home_obj_id": "-10",
  "language": "en"
}
```

Edit `url`, `home_obj_id`, and the two-character `language` code (`en`, `it`, `fr`, or `de`) there to configure the instance, home folder, and preferred index language. `RHOBEE_URL` and `RHOBEE_LANGUAGE` override the configured values for one run; the URL should be the API root:

```sh
RHOBEE_URL=https://rhobee.example.com/api RHOBEE_LANGUAGE=en cargo run
```

In the login screen, edit the API URL if needed, enter your username and password, and press Enter. The password is masked and the session token is kept in memory. After login, the client opens the configured home folder, showing its index content for the selected language followed by its children; non-folder home objects open in details. It does not run a search automatically. If the home object cannot be loaded, the client remains logged in and reports the error in the search screen.

In the search screen, press `/` to enter a query and Enter to search. Use ↑/↓ to select results, Right to open a folder or display an object's content, Enter to view details, `o` to open a selected folder, and `h` to open the configured home folder. In a folder, Right opens the selected folder or object, Left or Backspace goes to the parent, `o` descends into a selected subfolder, `h` returns to the configured home folder, PgUp/PgDn scrolls index content, and `/` starts a search. In details, DBPage and DBNews render their HTML with terminal formatting; DBNote displays its title and description. Left, Esc, or Backspace returns; Right or `o` opens a folder; ↑/↓ scrolls. Press `q` or Ctrl-C to quit.
