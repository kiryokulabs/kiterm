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

## Graphical settings acceptance

1. Open macOS Kiterm → Settings… with the mouse, then try Cmd+, too.
2. Select each included theme and inspect the preview; cancel once and verify
   the active terminal/theme is unchanged. Save a theme and verify all windows.
3. Search installed fonts in the dropdown, choose one, inspect icons/accented
   preview text, spacing and selection. Save; existing shell PIDs must survive.
4. Set a separate UI font, header/sidebar text sizes, comfortable density, padding,
   divider width and full paths. Inspect at normal and large font sizes.
5. Select Follow system and change macOS light/dark appearance; verify both ANSI
   terminal defaults and application chrome change, without restarting sessions.
6. Copy themes/example.toml to a custom filename, change colors, refresh/select
   it, save/reload. Invalid/deleted files should show errors and allow Settings.
7. Change cursor shape/blink, scrollback and scroll/resize speeds; test shell and
   Vim, nested panes, background terminals and mouse divider dragging.
8. Add an invalid/conflicting shortcut; saving must be disabled. Correct it,
   save, close Settings, then test the new binding and normal shell control keys.
9. Check workspace close confirmation remains on by default; explicitly disable
   and test it, then enable it again. Pane/tab/window/quit semantics are unchanged.
10. Restart Kiterm; settings and workspace structure should restore from disk.

This checklist is for local desktop acceptance; automated checks do not claim
that visual inspection or actual manual mouse/keyboard testing has occurred.

### Opacity desktop check

With another window behind Kiterm, open Settings → Appearance and set opacity to
85%, save, then try 50% and 100%. Inspect empty cells, text and terminal padding:
the default background should be uniformly translucent, text/headers solid, and
100% fully opaque. Test additional native windows and a restart. Cancel must keep
the previous value. Non-default application background colors remain opaque.

### System footer desktop check

- Inspect the 24px footer at normal/minimum window width and with Light/Dark themes.
- CPU/GPU meters should change with actual workloads; RAM/disk tooltips should give
  meaningful system totals. Disk means capacity, not I/O speed.
- Unsupported GPU counters must show —, not a simulated 0%. Allow ~2 seconds for
  initial CPU deltas; sparklines build from real samples over time.
- Compare clock to the computer's local time, including with no workspaces open.
- Open another window; both should use shared metric readings. Check shell input,
  pane resize, transparency and that toasts stay above the footer.
- Close the application and verify no metrics worker remains.

### Responsive footer update

- Workspace tests: 88 passed, 6 opt-in tests ignored; strict all-target Clippy,
  workspace check, formatting and release build passed on macOS.
- Both opt-in native metrics/host checks passed explicitly. Region and local IP
  came from native APIs; no public IP or physical-country lookup is claimed.
- Geometry tests cover six widths, exact halves, compact/full text, worst-case
  100% metric values and IPv6 ellipsis. Existing real-shell footer test passes.
- First test run failed on an overly strict assertion counting egui's own border
  line as application output. Replaced that assertion with actual center-divider
  geometry verification; the full suite was rerun and passed.
- Desktop acceptance still needed: resize from full to half-screen, inspect
  compact labels/bars and metadata, hover full IPv6/date, disconnect/reconnect
  network (allow ~5 seconds), and compare region to macOS region settings.

### Battery / power / interface traffic update

- macOS workspace suite: 98 passed, 6 opt-in ignored. Formatting, workspace check,
  strict all-target Clippy and release build passed.
- Both native host/metrics checks passed explicitly: real Wi-Fi classification,
  internal battery percentage + AC/not-charging state, 64-bit counters and rate.
- Tests cover native battery dictionaries, complete/truncated routing messages,
  monotonic rate deltas/reset/switch/missing baselines, Linux sysfs/proc fixtures,
  and compact/full footer geometry with all new fields populated.
- Linux cross-check attempted offline but blocked by missing cached
  fontconfig-parser; only a macOS Rust target is installed. Linux-specific
  reader fixtures execute on macOS; no Linux hardware/desktop success claimed.
- Release process launched with isolated temp config/data and /bin/sh, then
  stopped via Ctrl+C. Existing macOS XPC warnings remain; this is not visual
  acceptance of the native footer.
- Local checklist: plug/unplug charger, observe charging vs not-charging tooltip,
  test a battery-less machine, transfer data, switch Wi-Fi/Ethernet, disconnect,
  and shrink to half-screen. Allow five seconds for macOS metadata changes and
  two readings for rates. On Linux also check absent/restricted sysfs nodes.

### Settings / workspace-sidebar visual polish

- Workspace suite: 104 passed, 6 opt-in ignored; workspace check, fmt, strict
  all-target Clippy and release build passed on macOS.
- New geometry/event tests visit all six settings categories at 640×480 and
  1200×800 with dark/light themes and a large configured UI size; Save/Cancel/
  Reset remain in the viewport. Preferences and live shell PIDs are unchanged.
- Sidebar test verifies title removal, row padding/spacing, name ellipsis, active
  marker and full-row workspace-selection clicks. Existing context/close tests pass.
- Initial restyle clipped footer actions because a vertical separator stretched
  the parent horizontal layout. Bounded the body before placing footer controls;
  reran all affected settings tests successfully.
- Native release smoke used isolated temp config/data and /bin/sh. It remained
  running until Ctrl+C; existing XPC warnings persist. No manual visual acceptance.
- Local check: inspect navigation/forms/inputs, saved custom UI font, light/dark
  preview, minimum window size, scrolling/errors, sidebar resize and context menu.

### Compact dialog typography / non-collapsible Settings

106 workspace tests passed; strict Clippy, check, fmt and release passed. New
headless tests seed a collapsed Settings state, open it with a 28px global UI font,
double-click the title and verify content remains open and titles stay 16px.
Rename tests verify 13px controls, action alignment, Enter/Escape semantics and
unchanged live PTY PID. Native visual review remains local.

### Compact rename / universal modal Escape

108 tests passed; check, strict Clippy, release and fmt passed. Regression tests
bound rename geometry at normal/large UI sizes, cancel every modal type, preserve
preferences/workspaces/live PID, verify layered-modal priority and route Escape
back to the terminal when no modal is open. The action-row layout, not the 16px
padding, caused excessive rename height; the row is now bounded to its contents.
Native visual inspection remains local.

### Split-parent directory inheritance

110 workspace tests passed, 6 opt-in ignored; fmt, workspace check, strict
all-target Clippy and release build passed. Model tests cover selected-tab versus
workspace-root directories, right/down and nested panes. Native macOS real-shell
tests execute cd into a path containing spaces/Unicode, deliberately throttle the
regular refresh and verify actual child cwd/pwd for both shortcuts and header
actions, including a nonfocused source pane; parent PID remains unchanged.
Linux uses the native /proc/<pid>/cwd link for the same lookup contract, but actual
Linux runtime/cross-build was not performed here. Denied lookups keep last-known
metadata; missing/unusable spawn directories still report the existing error.
