# Install planecli

Choose one way to install v0.7.0. All three build the CLI from the same release.

## mise

With mise and Rust installed, run this in your project. It saves the tool in your mise config.

```sh
mise use 'cargo:https://github.com/nguyenhuy158/planecli@tag:v0.7.0'
mise exec -- planecli --version
```

## Homebrew

Add the planecli repository as a tap. Homebrew installs Rust if it needs it.

```sh
brew tap nguyenhuy158/planecli https://github.com/nguyenhuy158/planecli
brew install nguyenhuy158/planecli/planecli
planecli --version
```

## Cargo

Install [Rust](https://rustup.rs/) and run:

```sh
cargo install --locked --git https://github.com/nguyenhuy158/planecli --tag v0.7.0
planecli --version
```

Next, [connect your workspace and find a task](quick-start.md).
