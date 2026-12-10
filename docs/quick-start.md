# Find your first task

1. [Install planecli with mise, Homebrew, or Cargo](install.md). Run `planecli --version` to check it.

2. In Plane, open **Profile Settings → Personal Access Tokens → Add personal access token**. Name the token `planecli` and copy it. Run `planecli login` in your terminal. Enter your workspace slug (for example, `demo` in `https://app.plane.so/demo/`) and paste the token at the hidden prompt. For your own Plane server, run `planecli login --base-url https://plane.example.com --workspace demo` using your real address and slug. [Plane token guide](https://developers.plane.so/api-reference/v2/authentication).

3. Run `planecli doctor` to check access to this workspace. It prints `{"ok": true}` on success. Run `planecli whoami` to see which account your API key uses. Then run `planecli project list`. Find your project under `results` and copy its `id`. Replace `PROJECT_ID` below to list up to ten work items.

   ```sh
   planecli workitem list --project-id PROJECT_ID --per-page 10
   ```

Already know the task number? Replace `DEMO-42` with the code you see in Plane.

```sh
planecli workitem retrieve-by-identifier --workitem-identifier DEMO-42
```

## Saved settings

Run `planecli config path` to print the file path. Run `planecli config view` to see the workspace and server in use, including any changes from your environment. Both commands work before login.

Login checks workspace access before it saves anything. It saves the token in your system keyring and the workspace settings in `~/.config/planecli/config.json`. If you set `XDG_CONFIG_HOME`, the file is under that folder instead.

```json
{"workspace":"demo","base_url":"https://api.plane.so"}
```

The environment variables `PLANE_WORKSPACE_SLUG`, `PLANE_BASE_URL`, and `PLANE_API_KEY` take priority. For CI or a machine without a keyring, set the key through your secret manager and run `planecli login --workspace demo --use-env-key`. Keep the key in the environment for later commands.

## Debug a failed command

Run `planecli config log-path` to find the error log next to your config. After a command fails, run `tail "$(planecli config log-path)"` in your terminal. Each line has the time, command name, CLI version, and HTTP status when available. Arguments, tokens, and response bodies stay out of the log.

Saved views use the Plane v2 API. On a self-hosted server that returns 404, run `planecli login --web` once. Enter your Plane email and password in the terminal. This needs email and password sign-in on the server. The CLI checks your access and saves the web session in your system keyring. Your password is never saved. Your API token still works for other commands.

Run `planecli view list` again to get a JSON list. Add `--project-id PROJECT_ID` for project views. When the session expires, run `planecli login --web` again. To open views in a browser, use `planecli view list --web-url`.
