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

### 気 application icon

111 workspace tests passed, 6 opt-in ignored; strict Clippy, check, fmt and release
passed. PNG alpha/dimensions and ICNS header tests passed. The opt-in main-thread
AppKit test decoded both PNG/ICNS and assigned the application icon; menu tests
still pass. Bundle script completed, plist lint and strict ad-hoc signature checks
passed, and the installed icon matches the committed resource.

Standalone release smoke runs until Ctrl+C with existing XPC warnings. Bundled
binary exited status 1; LaunchServices returned -10827/kLSNoExecutableErr despite
the executable existing. No successful Finder launch/Dock visual acceptance is
claimed. Linux/Wayland icon display remains untested. See assets/icon/README.md.

### User confirmation: Finder launch (2026-11-27)

The user reports that Kiterm.app opens successfully from Finder in their normal
macOS session. The previous -10827/kLSNoExecutableErr was observed only in the
automated environment; its cause was not isolated and is NOT a confirmed product
launch defect. This user confirmation supersedes the pending Finder check for
their local machine, not fresh-machine/download/Gatekeeper release acceptance.

Read-only distribution audit: current .app is thin arm64, signed ad hoc without a
TeamIdentifier/hardened-runtime flag; release signing/notarization pipeline is not
implemented. Dependencies shown by otool are system frameworks/libraries. Bundle
claims macOS 12 minimum; that version and Intel/Linux compatibility are unverified.

### AI usage dashboard — 2026-11-27

- Offline workspace suite: **127 passed, 0 failed, 8 opt-in ignored**.
- Formatting, workspace check, strict all-target Clippy, release build and local
  ad-hoc .app signature verification pass. Existing uncommitted icon/battery
  changes were retained.
- Explicit read-only user-history collector test passed: compatible Codex,
  Claude Code and OpenCode records found; Copilot detected without persisted
  usage events; Cursor local data found without verified active installation.
  First debug scan ~18s; unchanged-file cache scan ~0.33s. No conversations,
  credentials, paths or individual session identifiers printed.
- Explicit populated-dashboard headless test passed with real local metrics:
  three frames ~81ms in debug. This is not native GPU/frame-rate benchmarking.
- Real PTY regression verifies Cmd+J show/hide, non-modal shell input, pane PIDs,
  workspace switching and restoration of content height. Deterministic parser,
  quota/dedup/cache/symlink/calendar/geometry/dispatcher tests pass.
- An early pre-existing Linux battery fixture write returned EINVAL once; isolated
  rerun and subsequent full workspace suites passed without modifying that test.
- Python/non-TTY native bundle smoke aborted during macOS NSApplication process
  registration (SIGABRT / _RegisterApplication), before AI collection. Direct
  release launch under a PTY stayed alive until stopped and logged the existing
  LaunchServices/XPC warnings. A later bundle-under-PTY attempt exited 1 without
  diagnostics. These automation failures do not establish a Finder launch defect.
- Manual desktop inspection of the AI panel, native Cmd+J and Linux execution
  remain unverified here. See AI_USAGE.md for the local desktop checklist.
- Current user TOML has an explicit customized shortcut list without Cmd+J.
  It was not modified; add toggle_ai_usage in Settings → Shortcuts or TOML.

### Linux clipboard, context menu and scroll — 2026-12-08

- Copy/paste now follows Linux terminal conventions and egui-winit's event
  rewriting: Ctrl+C copies a live selection and otherwise writes SIGINT, Ctrl+V
  pastes the delivered clipboard text, and explicit Ctrl+Shift+C/V keep working.
  Selection is invalidated by typing, pasting or a plain left click.
- Right-click opens the pane context menu (egui 0.32 popups require a click
  sense; the previous hover-only id never responded on any platform) with
  Copy/Paste and the pane actions; headless test opens and closes it via
  synthesized pointer events.
- Wheel scrolling reads raw MouseWheel events per frame instead of egui's
  smoothed delta: X11/Wayland Line-unit notches previously dribbled across
  frames that were not always repainted, the "wheel click, not real scroll"
  feel. TUI apps that enable mouse tracking (1000/1002/1003 + 1006) now receive
  X10/SGR wheel reports at the hovered cell — this is what opencode, codex,
  claude code and similar tools require for real scrolling. Shift+wheel falls
  back to local scrolling; non-reporting alternate-screen apps keep arrows.
- Offline suite: 78 app tests (real PTYs) pass on Linux x86-64; strict Clippy
  and release build are green. Native wheel feel, trackpad momentum,
  Wayland/X11 clipboard services and mouse-heavy TUIs (opencode, vim mouse=a)
  still require the local desktop pass below:
  1. In `opencode`/`codex`: wheel scrolls the transcript smoothly per notch.
  2. In `vim -Nu NONE -n -i NONE` without `mouse=a`: wheel sends arrow motion;
     with `:set mouse=a` clicks/wheel are handled by vim itself.
  3. `less`: wheel scrolls; Shift+wheel in mouse-reporting apps scrolls buffer.
  4. Drag-select, Ctrl+C copies, plain click clears highlight, Ctrl+C
     interrupts again; Ctrl+V pastes including multiline into `cat`.
  5. Right-click menu: Copy/Paste work and Split/Zoom actions apply to the pane.
