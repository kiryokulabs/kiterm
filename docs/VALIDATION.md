> **Current pane-tab update:** see [PANE_TABS.md](PANE_TABS.md). Workspaces now own
> the split layout; each pane owns terminal tabs. Headers replace pane focus
> outlines and the global tab bar. Schema 2 migrates old state with a backup.
> Current workspace suite: 34 passed; earlier results/hierarchy below are historical.

# Current split-pane validation

See [SPLIT_PANES.md](SPLIT_PANES.md) for the full implementation/test report.
Current results supersede the historical initial-build blocker below:

- Workspace checks and release build pass on macOS.
- Workspace suite: 29 passed, 3 older opt-in tests ignored.
- Explicit PTY suite excluding sandbox-blocked top: 2 passed.
- Formatting and strict workspace/all-target Clippy pass.
- Real PTY/egui event tests cover splits, unique PIDs, input/control keys,
  workspace switches, nested focus, mouse resizing/close and persistence restore.
- Native process launch attempted; macOS XPC errors and unavailable display/
  System Events prevent visual/manual acceptance here. The isolated test process
  was stopped. Native OS shortcuts/window operations require local checks.

---
## Historical initial implementation record

# Validation record

## Current environment

- Empty repository initially; macOS 26.3, Rust/Cargo 1.89.0.
- `cargo metadata --no-deps --format-version 1`: passed (eleven crate manifests).
- `cargo fmt --all -- --check`: passed.
- `cargo fetch` and online `cargo check --workspace`: failed resolving
  `index.crates.io` (network/DNS restricted).
- Offline check, test and Clippy attempts: blocked because `eframe` and other
  required crates are not cached. **No compilation or test success is claimed.**
- A temporary attempt to test model crates against cached sources also failed:
  cached registry packages are incomplete. It did not alter production dependencies.
- GPU launch, real shell execution, interactive vim/top tests, persistence restart
  acceptance and .app packaging: **not executed**.

## Required completion steps once Cargo has network access

1. Run `cargo build --workspace`. Resolve any compile/API/MSRV problems; retain
   the generated `Cargo.lock` and inspect resolved winit/wgpu versions.
2. Run `cargo test --workspace` and `cargo clippy --workspace --all-targets -- -D warnings`.
3. Run opt-in PTY tests documented in README (requires vim and macOS top).
4. Launch `cargo run --release` in a local macOS desktop session and check:
   - Real shell prompt; UTF-8 (`printf 'é 界\n'`), ANSI and 256/truecolor output.
   - `ls`, `pwd`, `cd /tmp`, `git status` in a repository, `cargo build` here.
   - `top`: live display, resize and Ctrl+C; `vim -Nu NONE -n -i NONE`: edit,
     cursor keys, resize and `:q!`, primary screen restoration.
   - Ctrl+C, Ctrl+D, Ctrl+Z; foreground job stopped/resumed with `fg`.
   - New workspace with another directory, rename, select by number/cycle.
   - Start `sleep 4; echo still-alive` in one tab; switch workspaces; return and
     verify output. Repeat with multiple tabs and another shell variable per tab.
   - Tab close, workspace close, close-last-tab, empty-window new workspace.
   - Every documented shortcut; no focused sidebar button steals terminal keys.
   - Mouse text selection, copy/paste with Unicode and multiline bracketed paste.
   - Trackpad scrollback, font changes, sidebar visibility, Retina resizing.
5. Quit via window close, relaunch; verify workspace names/directories, tabs,
   active IDs, preferences restored with new processes. Inspect schema JSON.
6. Use separate `KITERM_*_DIR` temp directories to test bad JSON, future schema,
   missing directories and invalid TOML. Confirm existing state is not overwritten.
7. Run `./scripts/bundle-macos.sh`; launch `target/Kiterm.app` using Finder/open.
8. Update this record with actual outcomes. M1 is not complete before these pass.
