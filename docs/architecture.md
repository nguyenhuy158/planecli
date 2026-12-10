# How the code works

planecli uses hexagonal architecture. Each command starts in the terminal and ends with JSON on success or a message on stderr on failure.

1. The CLI adapter in `src/cli.rs` reads the command and its flags. The command list is in `src/resources.json`.
2. `src/main.rs` connects the CLI to the app and the HTTP adapter. It also keeps the short work item commands from v0.1.0.
3. The app in `src/resource.rs` checks required fields and calls the matching Rust module. These modules use the `PlaneApi` port to read and change Plane data. The short commands use the `Plane` port in `src/core.rs`.
4. `src/http.rs` sends API calls. `src/file_http.rs` handles file transfers. File storage receives its own upload form. The Plane API key goes only to the configured Plane API.

The [test guide](test.md) shows how to run the Rust CLI and Python tools against the same local server. Python is only needed for these comparison tests.
