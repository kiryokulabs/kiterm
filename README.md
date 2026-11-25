# Kiterm

Native Rust workspace-oriented terminal for macOS. Uses a real PTY and
`alacritty_terminal`, painted by egui over wgpu in a winit window. No browser,
webview, external terminal UI, Swift, Electron, Tauri, Docker, or async runtime.

**Pane-tab update:** every pane has its own path header and terminal tabs. Cmd+T
opens a terminal in the focused pane; there is no global terminal tab bar or pane
focus outline. Workspace tests (44), strict Clippy, checks and release build pass
on macOS. See [pane-tab behavior and migration](docs/PANE_TABS.md); native visual
acceptance still requires a local desktop check.

## Build and run

Requirements: macOS desktop session, Rust 1.89+ and Xcode Command Line Tools,
Internet access for the initial Cargo dependency download, a Metal-capable GPU.

```sh
cargo build --workspace
cargo run --release
```

The first window starts a login shell (`$SHELL`, falling back to `/bin/zsh` on
macOS) in your home directory. A shell path, not a command line, is expected.
`Cargo.lock` records the resolved dependency versions.

## Workspaces and tabs

- **⌘N** or sidebar **+**: create a named workspace and assign its directory.
- **⌘⇧R** or workspace context menu: rename.
- **⌘⇧T**: reopen the last closed pane or confirmed workspace, with fresh shells.
  Closure history lasts for the current window/session, not across app restarts.
- **⌘⇧W** or workspace context menu: request workspace closure; confirmation is required.
- **⌘1–8**, **⌘9** (last), **⌃⌘[ / ]**: select/cycle workspaces.
- **⌘D** / **⌘⇧D**: split the focused terminal right / down with a new shell.
- **⌥⌘←/→/↑/↓**: spatial pane focus; click a pane to focus it.
- Drag a divider to resize. Each pane's **×** or **Ctrl+D** closes only that pane.
- **⌃⌘←/→/↑/↓**: resize left/right/up/down; **⌘⇧H** flashes the focused pane.
- **⌘⇧Enter**: toggle pane zoom; **⌃⌘⇧=** equalizes binary split ratios.
- **⌘T** / pane header **+**: new terminal in that pane, inheriting the selected terminal’s directory.
- **⌘W** / terminal **×**: close that terminal. Its last terminal closes the pane (or workspace if it was the last pane).
- **⌘⇧[ / ]**, **⌃Tab / ⌃⇧Tab**: previous/next terminal in the focused pane.
- **⌃1–8** / **⌃9**: select terminal / last terminal within the focused pane.
- **⌘B** / top-left chevron: toggle sidebar.
- **⌥⌘E**: edit workspace description.
- **⌘,** / **⌘⇧,**: settings TOML editor / reload configuration.
- **⌘⇧N**, **⌃⌘W**, **⌃⌘F**, **⌘Q**: new window, close window, fullscreen, quit.
- Drag terminal text to select; **⌘C** copies, **⌘V** pastes.
- **⌘K** clears saved scrollback, not the visible screen.
- **⌘+**, **⌘=**, **⌘-**, **⌘0** adjust/reset terminal font size.
- Scroll wheel/trackpad scrolls history; alternate-screen scroll sends arrows.
- Ctrl+C, Ctrl+Z and other unbound terminal control keys go to the PTY.
  Ctrl+D is reserved for pane closing instead of shell EOF.

The core split/tab/workspace actions have headless event and real-PTY tests;
actual native modifier handling and window controls still require local testing.
Closing a whole workspace requires confirmation, including when its final terminal
is closed. Cancel/Esc keeps all sessions running; Cancel is focused initially.
Closing an ordinary terminal or pane remains immediate. Switching never closes sessions.

## Configuration and state

macOS files:

```
~/Library/Application Support/Kiterm/config.toml
~/Library/Application Support/Kiterm/state.json
```

Copy [config.example.toml](config.example.toml) to `config.toml` if desired; no
manual configuration is needed. Restart to apply config edits. A supplied TOML
file takes precedence over persisted preferences. When absent, preferences
(including font size and sidebar visibility) restore from JSON. ⌘0 resets to the
font size at application launch.

`keybindings`, when supplied, replaces the entire default list. Each entry has a
`shortcut` and `action`; action names are listed in
`crates/keybindings/src/lib.rs`. Workspace selectors use
`action = { select_workspace = 1 }` (1–8 by position; 9 means last).

The JSON schema is versioned (`schema_version = 2`). Version 1 migrates with an
original `state.v1.json` backup: the active split layout remains, and old global
tabs become local terminals in its focused pane. Writes use a unique temporary
file, sync, rename and directory sync. State saves on structural actions, directory
changes and orderly shutdown. Restart restores pane/tab structure, selection and
last-known terminal directories with fresh shell processes, not screen contents
or running jobs. Invalid/future state stops startup instead of overwriting data.
See [migration details](docs/PANE_TABS.md).

For isolated testing, override directories without touching normal state:

```sh
KITERM_CONFIG_DIR=/tmp/kiterm-config KITERM_DATA_DIR=/tmp/kiterm-data cargo run
```

## Tests and checks

```sh
cargo fmt --all -- --check
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
# Real PTY tests: shell, session independence, resize, vim, macOS top
cargo test -p kiterm-terminal --test pty -- --ignored --test-threads=1
```

The app integration tests execute real `/bin/sh` PTYs by default. The additional
PTY/Vim/top suite is opt-in because it runs local login-shell startup scripts and
interactive programs. Do not run these tests as root.
Follow the [manual acceptance checklist](docs/VALIDATION.md) as well: headless
PTY tests cannot prove native input or GPU rendering works.

## Optional local .app bundle

```sh
./scripts/bundle-macos.sh
open target/Kiterm.app
```

The script builds release, assembles a local bundle and ad-hoc signs it. It does
not require the App Store, a paid developer account, or notarization. It must be
run on macOS; no bundle has been produced yet in the restricted environment.

## Scope and limitations

- Extra native windows have independent state files but are not automatically
  reopened on next launch. Root state/split restoration is tested.
- Cmd+W closes one terminal; Ctrl+D / pane × closes all terminals in a pane.
  Removing the final pane with Ctrl+D is refused.
- No terminal mouse-reporting protocol, hyperlinks, images, advanced keyboard
  protocols, ligatures or accessibility-specific terminal navigation.
- Basic cell text/color/cursor rendering; no bold/italic face selection or cursor
  blinking. Unicode width/combining state comes from Alacritty; visible glyphs
  depend on installed/fallback fonts. Complex-script cell shaping is not verified.
- macOS is the initial target. Linux X11/Wayland windowing features are enabled,
  but Linux builds and its clipboard/control-key behavior are not tested. Live
  working-directory lookup is macOS-only; denied/unsupported lookups retain the
  last-known terminal directory.
- OSC 52 remote clipboard access is intentionally disabled.
- No process or terminal-buffer restoration across restarts, no external config-file watcher (explicit reload is supported),
  no multi-instance state locking, no crash recovery beyond last atomic save.
- Session creation failures appear in the pane; fix the directory/shell and
  restart, or close that tab and create another. Shell exit leaves output visible.
- Busy inactive sessions can request redraws; damage-based partial GPU updates are
  not implemented. Live directory headers poll once per second while the app is open.

[Architecture and dependencies](docs/ARCHITECTURE.md)
