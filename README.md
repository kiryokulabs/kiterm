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

Check [GitHub Releases](https://github.com/kiryokulabs/kiterm/releases) for
available downloads. You don't need Rust to use the packaged app.

### macOS — Apple Silicon

Download the `.dmg`, open it and drag **Kiterm.app** into **Applications**.

The current build isn't notarized by Apple, so macOS may block the first launch.
If you trust the download, try opening it, then go to **System Settings →
Privacy & Security → Open Anyway**. Managed Macs may not allow this.
[Apple's first-launch guide](https://support.apple.com/en-us/102445).

You don't need a paid Apple Developer account to install or build Kiterm.
Compiling locally is another option below, but it doesn't notarize the app.

### Linux — x86_64

On Debian/Ubuntu, download the `.deb` and install it with APT:

```sh
sudo apt install ./kiterm-VERSION-linux-amd64.deb
```

Replace `VERSION` with the version you downloaded. APT resolves the package's
declared dependencies from your configured repositories.

The `.tar.gz` is for manual installation: extract it and run `./kiterm`.
It doesn't bundle system libraries or GPU drivers, so it isn't a universal
Linux build. Current packages are x86_64/glibc, not ARM or Alpine/musl.


## Run from source

Prefer to build it yourself? Install [Rust](https://rust-lang.org/tools/install/)
and Git first. The minimum Rust version is listed in [Cargo.toml](Cargo.toml).

On macOS, install Xcode Command Line Tools with `xcode-select --install`.
On Debian/Ubuntu, install the build dependencies:

```sh
sudo apt update
sudo apt install build-essential pkg-config libfontconfig1-dev \
  libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libx11-dev \
  libxcursor-dev libxrandr-dev libxi-dev libgl1-mesa-dev libegl1-mesa-dev
```

Other Linux distributions need the equivalent development packages.

Clone the repo:

```sh
git clone https://github.com/kiryokulabs/kiterm.git
cd kiterm
```

**macOS:** build a local app bundle, then open it:

```sh
sh scripts/bundle-macos.sh
open target/Kiterm.app456
```

You can move that app into Applications. It uses a local ad-hoc signature, not
Apple notarization, and doesn't require a Developer Program membership.

**Linux:** build and install for your user:

```sh
sh scripts/install-linux.sh
~/.local/bin/kiterm
```

The default install goes into `~/.local/bin` and adds a desktop entry. Source
builds take longer and need the toolchain; once installed, you don't need to
launch Kiterm through Cargo.

## Make it yours

On macOS, open **Kiterm → Settings…** or press **Cmd+,**. You can also edit
`~/.config/kiterm/config.toml` directly; Kiterm creates it on first launch.
Linux respects `XDG_CONFIG_HOME`.

[Settings](docs/SETTINGS.md) covers the options, and
[shell setup](docs/SHELL_CONFIGURATION.md) explains how your existing prompt fits in.

## Dig a little deeper

- [Panes and tabs](docs/PANE_TABS.md)
- [Architecture](docs/ARCHITECTURE.md) — winit, wgpu and the Alacritty emulation core.
- [Release workflow](.github/workflows/release.yml)

Working on the code? These are the usual checks:

```sh
cargo fmt --all -- --check
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
```

## License

Copyright © 2026 Kiryokulabs. Kiterm is available under the [MIT license](LICENSE).
The Kiterm name and logo are covered separately by our [trademark policy](TRADEMARKS.md).
