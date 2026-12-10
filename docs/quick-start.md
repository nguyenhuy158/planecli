# Find your first task

1. Install Rust with [rustup](https://rustup.rs/). Open a new terminal. Install planecli and check its version.

   ```sh
   cargo install --locked --git https://github.com/nguyenhuy158/planecli --tag v0.2.0
   planecli --version
   ```

2. Get an API key from your Plane profile settings. Find the workspace name in your Plane URL. For example, in `https://app.plane.so/demo/projects/`, it is `demo`. In Bash or Zsh, replace `demo` below and run these lines. Paste the key when asked. The key stays hidden while you type.

   ```sh
   export PLANE_WORKSPACE_SLUG=demo
   printf 'Plane API key: '
   read -rs PLANE_API_KEY
   printf '\n'
   export PLANE_API_KEY
   ```

   Plane Cloud users can go to step 3. For your own Plane server, also run `export PLANE_BASE_URL=https://plane.example.com` with your server address.

3. Run `planecli project list`. Find your project under `results` and copy its `id`. Replace `PROJECT_ID` below to list up to ten work items.

   ```sh
   planecli workitem list --project-id PROJECT_ID --per-page 10
   ```

Already know the task number? Replace `DEMO-42` with the code you see in Plane.

```sh
planecli workitem retrieve-by-identifier --workitem-identifier DEMO-42
```

These commands only read data. If you see `Set PLANE_API_KEY` or `Set PLANE_WORKSPACE_SLUG`, repeat step 2 in the terminal where you run planecli.
