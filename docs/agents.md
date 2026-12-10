# Use planecli with Claude Code, Codex, or omp

[Install planecli and set up your workspace](quick-start.md). Run `planecli doctor` once. Start your agent with access to the same user config and keyring. The agent needs a shell with access to planecli and your Plane server. It can call the CLI directly.

Paste this into Claude Code, Codex, or omp. Replace `DEMO-42` with your task number.

```text
Use planecli in the shell to read DEMO-42. Show its title and a short
summary. Only read data. Keep my API key out of the answer.
```

## Commands for the agent

- Run `planecli --help` to find a group and `planecli workitem --help` to find an action. Use the action's `--help` to check its flags.
- To read the task above, run `planecli workitem retrieve-by-identifier --workitem-identifier DEMO-42`. Read JSON from stdout. If the command fails, check the exit code and read stderr.
- For a project name, run `planecli project list` and use the matching `id` from `results`. Ask which project to use if several names match.
- Use the saved login or the key in the environment. If login is missing, ask the user to run `planecli login` in their terminal. Keep keys out of prompts, files, and logs.
- Create, change, or delete items only when the user asks for that action. If a write times out, read the item or check the list before trying again.
