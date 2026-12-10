# Test the CLI

Build the Rust app. The first test runs it against a local HTTP server.

```sh
cargo build
python3 tests/test_cli.py
```

To compare commands with Plane MCP, get the same Python code used for this port. Run these commands from the planecli folder. You need Git and uv.

```sh
git clone https://github.com/makeplane/plane-mcp-server ../plane-mcp-test
git -C ../plane-mcp-test checkout --detach ebc0053c2b3b7583969b9dc5d555e5188aa69492
uv sync --project ../plane-mcp-test --frozen --extra dev
../plane-mcp-test/.venv/bin/python tests/test_parity.py
```

The test runs the Python tool and the Rust command with the same input. It checks each HTTP method, path, query, body, API key, and JSON result. Both use a test key and a local server.

Add `--write-checklist` to the last command to update the [feature checklist](features.md) after all tests pass.
