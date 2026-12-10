# planecli

[Documentation](https://nguyenhuy158.github.io/planecli/)

## TL;DR

Use Plane from your terminal. List projects, find a task, or create a work item. The CLI has 233 actions in 33 groups and prints JSON.

- **Using Plane yourself?** [Set up your key and find your first task](docs/quick-start.md).
- **Using Claude Code, Codex, or omp?** [Give your agent a ready-to-use prompt](docs/agents.md).

## Install

Choose [mise, Homebrew, or Cargo](https://nguyenhuy158.github.io/planecli/install.html). With Cargo, run:

```sh
cargo install --locked --git https://github.com/nguyenhuy158/planecli --tag v0.3.0
planecli --help
```

## Use

Set `PLANE_API_KEY` to your API key and `PLANE_WORKSPACE_SLUG` to your workspace name in the URL. For your own Plane server, also set `PLANE_BASE_URL`.

```sh
planecli project list
planecli workitem list --project-id PROJECT_ID --per-page 10
planecli workitem retrieve-by-identifier --workitem-identifier DEMO-42
planecli workitem create --project-id PROJECT_ID --name "Fix the page"
planecli workitem update --help
```

[Versions and open work](https://github.com/nguyenhuy158/planecli/milestones) · [Original Plane MCP server](https://github.com/makeplane/plane-mcp-server)

The `work-item` commands from v0.1.0 still work. Use `workitem` for the full set.

[How the code works](docs/architecture.md) · [Feature checklist](docs/features.md) · [Run the tests](docs/test.md)
