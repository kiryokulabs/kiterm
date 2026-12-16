# Kiterm

A native terminal built in Rust, with a place for each project.

Keep your projects in separate workspaces, split a pane when you need another
shell, and switch around without stopping what's running. Nothing fancy to learn
before you can get to work.

## What's inside

- Workspaces in a compact sidebar, with split panes and tabs inside each pane.
- Your own shell and prompt, including existing Oh My Zsh / Powerlevel10k setups.
- Themes, fonts, transparency and shortcuts you can make your own.
- Git activity and local AI usage panels, there when you want them.
- A small footer for system stats, battery and network activity.

Kiterm remembers your workspace layout between launches. It starts fresh shells
when you reopen it; it doesn't bring back running commands.

## Get Kiterm

Check [GitHub Releases](https://github.com/kiryokulabs/ki-term/releases) for
available downloads. The initial packages target **macOS Apple Silicon** and
**Linux x86_64**. No installer for your machine yet? You can build from source.

The macOS build isn't notarized. See the [installation notes](docs/RELEASING.md)
for first-launch instructions, Linux packages and current release limitations.

## Run from source

With Rust and your platform's build tools installed, run this from the repo:

```sh
cargo run --release --locked
```

To build a macOS installer:

```sh
sh scripts/package-macos.sh
```

For Linux prerequisites and packaging, see [Packaging and releases](docs/RELEASING.md).
The minimum Rust version is listed in [Cargo.toml](Cargo.toml).

## Make it yours

On macOS, open **Kiterm → Settings…** or press **Cmd+,**. You can also edit
`~/.config/kiterm/config.toml` directly; Kiterm creates it on first launch.
Linux respects `XDG_CONFIG_HOME`.

[Settings](docs/SETTINGS.md) covers the options, and
[shell setup](docs/SHELL_CONFIGURATION.md) explains how your existing prompt fits in.

## Dig a little deeper

- [Panes and tabs](docs/PANE_TABS.md)
- [Architecture](docs/ARCHITECTURE.md) — winit, wgpu and the Alacritty emulation core.
- [Building and publishing releases](docs/RELEASING.md)

Working on the code? These are the usual checks:

```sh
cargo fmt --all -- --check
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
```
