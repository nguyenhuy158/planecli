# planecli

Use Plane from your terminal. Commands print JSON.

## Install

Install Rust and run:

```sh
cargo install --git https://github.com/nguyenhuy158/planecli
planecli --help
```

## Use

Set `PLANE_API_KEY` to your API key and `PLANE_WORKSPACE_SLUG` to your workspace name in the URL. For your own Plane server, also set `PLANE_BASE_URL`.

```sh
planecli project list
planecli work-item list --project PROJECT_ID
planecli work-item get --project PROJECT_ID --id ITEM_ID
planecli work-item create --project PROJECT_ID --name "Fix the page"
planecli work-item update --project PROJECT_ID --id ITEM_ID --fields '{"name":"Check the page"}'
```

[Versions and open work](https://github.com/nguyenhuy158/planecli/milestones) · [Original Plane MCP server](https://github.com/makeplane/plane-mcp-server)

[Feature checklist](docs/features.md) · [Run the tests](docs/test.md)
