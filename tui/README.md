# rhobee-tui

A standalone Rust terminal client for the ρBee REST API. The current version supports login and searching objects.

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

By default, the API URL is `http://localhost:1971`. Set `RHOBEE_URL` to use another instance; the URL should be the API root:

```sh
RHOBEE_URL=https://rhobee.example.com/api cargo run
```

In the login screen, edit the API URL if needed, enter your username and password, and press Enter. The password is masked and the session token is kept in memory. In the search screen, press `/` to enter a query, Enter to search, ↑/↓ to select results, `r` to refresh, and `q` or Ctrl-C to quit.
