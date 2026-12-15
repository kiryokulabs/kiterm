> **Current pane-tab update:** see [PANE_TABS.md](PANE_TABS.md). Workspaces now own
> the split layout; each pane owns terminal tabs. Headers replace pane focus
> outlines and the global tab bar. Schema 2 migrates old state with a backup.
> Current workspace suite: 34 passed; earlier results/hierarchy below are historical.

# Split panes and local cmux shortcuts

## Root cause

This checkout already had a serializable binary `Layout` tree, an app helper that
could draw its leaves, and independent sessions keyed by pane UUID. It did **not**
have split actions/default bindings, tree mutation, spatial focus, pane removal,
minimum-aware geometry, or draggable dividers. Cmd+D was not stolen by the PTY:
it found no application action, and the existing terminal encoder rejected Cmd
input. Consequently nothing happened.

Existing persisted preferences also contain the previous complete default
shortcut list. Only that exact old shipped list is upgraded on startup; explicit
TOML bindings and customized persisted lists are preserved.

## Architecture changes

No crates or dependencies were added. `app` adds TOML as a direct dependency on
the already-used workspace crate. Existing PTY/emulator/rendering components stay
in place; the workspace manager still owns no GPU resources.

- `layout`: edits the existing binary tree; computes logical-point rectangles,
  divider paths/minimums, spatial neighbors and resize limits without UI types.
  `Horizontal` explicitly means children left-to-right / vertical divider;
  `Vertical` means children top-to-bottom / horizontal divider. Serialization
  names and geometric meanings remain backward compatible.
- `workspace::Tab`: creates/focuses/removes leaves and selects a valid nearest
  neighbor on close. Last-leaf removal is refused. New panes focus immediately.
- `app`: starts a new PTY successfully before committing a split, renders each
  leaf, resizes each session's grid/PTY, paints focus/flash borders, and handles
  mouse dividers. The existing session resize cache avoids duplicate PTY resizes.
  The emulator lock covers kernel/grid resizing so SIGWINCH output cannot race
  ahead and be parsed against the old grid.
- Native terminal keys still route through the central dispatcher before PTY
  encoding. Structural key-repeat cannot create accidental repeated panes/tabs/
  windows; held resize keys do repeat. Editor dialogs retain normal text input.
- Terminal focus notifications and cursor visibility follow the active pane.
  Every pane retains its independent emulator, PTY, dimensions and process.
- Native extra windows use eframe viewports with independent `App`/session state
  and window-scoped UI IDs. Closing a child removes only its sessions. Closing the
  root while children remain hides its coordinator; Quit closes all viewports.
- Settings opens a validated TOML editor; Save and apply writes/reloads config.
  Reload applies appearance/keybindings across live windows without restarting
  existing shells; state propagation has a dedicated test.
- Description and per-tab zoom use optional/defaulted serde fields: schema 1 files
  from before this change still load. Atomic JSON persistence remains unchanged.

## Shortcuts implemented in the dispatcher and action handlers

| Keys | Action |
|---|---|
| Ctrl+D | Close focused pane (last leaf stays open) |
| Cmd+D / Cmd+Shift+D | Split focused pane right / down |
| Option+Cmd+Left/Right/Up/Down | Spatial pane focus |
| Ctrl+Cmd+Left/Right/Up/Down | Move bordering divider left/right/up/down, 20 logical points |
| Cmd+Shift+H | Flash focused pane |
| Cmd+Shift+Enter | Toggle focused-pane zoom |
| Ctrl+Cmd+Shift+= | Reset all binary split ratios to 50/50 |
| Cmd+, / Cmd+Shift+, | Settings / reload configuration |
| Cmd+Shift+N / Ctrl+Cmd+W | New native window / close window |
| Ctrl+Cmd+F / Cmd+Q | Toggle fullscreen / quit application |
| Option+Cmd+E | Edit workspace description |
| Ctrl+1–8 / Ctrl+9 | Select tab by position / last tab |

The same actions use the Linux default table, where ⌘ does not exist and bare
Ctrl stays with the shell (tables: README “Default shortcuts on Linux”):

| Keys (Linux) | Action |
|---|---|
| Ctrl+Alt+X | Close focused pane (last leaf stays open); Ctrl+D keeps sending shell EOF |
| Ctrl+Shift+D / Ctrl+Shift+Alt+D | Split focused pane right / down |
| Ctrl+Alt+Left/Right/Up/Down | Spatial pane focus |
| Ctrl+Shift+Alt+Left/Right/Up/Down | Move bordering divider left/right/up/down, 20 logical points |
| Ctrl+Shift+Alt+H | Flash focused pane |
| Ctrl+Shift+Alt+Enter | Toggle focused-pane zoom |
| Ctrl+Shift+Alt+= | Reset all binary split ratios to 50/50 |
| Ctrl+Shift+, / Ctrl+Shift+Alt+, | Settings / reload configuration |
| Ctrl+Shift+Alt+N / Ctrl+Shift+Alt+Q | New native window / close window |
| Ctrl+Alt+F / Ctrl+Shift+Q | Toggle fullscreen / quit application |
| Ctrl+Alt+E | Edit workspace description |

Existing workspace/tab/font/clipboard/scrollback bindings remain intact. Cmd+W
**still closes the current tab, including its panes**, as required by the existing
hierarchy and requested regression tests. Individual panes close with their
minimal header × or Ctrl+D (`close_pane`). Ctrl+D is consumed by the app instead
of sending shell EOF.
A one-pane tab has no close-pane button or divider; use Cmd+W to close its tab. Ctrl+D leaves that last pane open.

All controls and menu items invoke actions rather than owning shortcuts. The
existing TOML list still replaces defaults when supplied. Snake-case action IDs
are canonical; new pane actions also accept cmux-style camelCase aliases, e.g.
`splitRight`, `splitDown`, `focusLeft`, `resizePaneLeft`, `equalizeSplits`.
`Option` and the existing `Alt` modifier spelling are both accepted.

### Resize shortcut override

Resize defaults are **Ctrl+Cmd+arrows**, per the user's correction. The previous
Ctrl+Shift+H/J/K/L defaults are no longer bound. Flash remains **Cmd+Shift+H**;
focus remains **Option+Cmd+arrows**. Exact previous persisted defaults upgrade
automatically; custom configurations remain unchanged. References inspected:

- [Current official shortcut implementation](https://github.com/manaflow-ai/cmux/blob/main/Sources/KeyboardShortcutSettings.swift)
- [Official shortcut documentation](https://cmux.com/docs/keyboard-shortcuts)
- [Workspace/pane integration reference](https://github.com/manaflow-ai/cmux/blob/main/Sources/Workspace.swift)

No Swift/AppKit implementation was copied into this Rust application.

## Automated results

Executed on macOS:

```sh
cargo fmt --all -- --check
cargo check --workspace --offline
cargo test --workspace --offline
cargo clippy --workspace --all-targets --offline -- -D warnings
cargo build --release --offline
cargo test -p kiterm-terminal --test pty --offline -- \
  --ignored --skip interactive_top_can_be_interrupted --test-threads=1
```

- Workspace suite: **29 passed**, no failures; 3 older opt-in PTY tests skipped.
- Explicit older PTY suite: **2 passed** (shell/resize/independence and interactive
  Vim); top excluded because this sandbox previously refused its execution.
- Check, formatting, strict Clippy and release build: passed.
- Layout tests cover right/down orientation, nested splits, sibling collapse,
  directional geometry/focus, invalid mutations, tiny windows, four-way resize,
  minimum limits and equalization.
- Headless egui app integration uses **real PTYs**, not fixture output: three
  distinct shell PIDs; different commands; ordinary keyboard input; Ctrl+C;
  background output while switching workspaces; pane close and surviving input;
  persisted trees/fresh processes on restore; existing tab/workspace shortcuts.
- Mouse events pass through actual egui widgets to focus panes, drag a divider,
  close a pane, and verify PTY size against emulator size using `stty size`.
- A Unix lifecycle test verifies the closed PTY's shell is reaped (ESRCH) and a
  second shell remains alive.

## Native/manual status and limitations

A release process was started with isolated `/tmp` config/state. macOS emitted
LaunchServices/XPC errors; it remained running until stopped with Ctrl+C through
the execution tool. **A visible native window and manual keyboard/mouse behavior
could not be verified here.** System Events failed with -10827 and screencapture
reported `could not create image from display`. Headless event tests are not a
substitute for native/GPU acceptance.

Remaining local checks: actual OS modifier handling, visual pane borders and
resizing, clipboard, settings editing/reload, multi-window close/quit/fullscreen,
and orderly quit/relaunch. Native window shortcuts are dispatch-tested and
compiled, not manually OS-tested. Full acceptance remains pending those checks.

- Minimum leaf size is 160×100 logical points (including pane chrome). Splitting
  refuses insufficient space. Dragging respects subtree minimums. If the OS window
  becomes smaller than all combined minimums, geometry shrinks proportionally
  rather than generating negative dimensions or crashing.
- Spatial neighbors must overlap along the perpendicular axis; no diagonal jumps.
- Equalize resets each binary ratio, not every leaf's absolute area in an
  asymmetrical tree. Zoom temporarily hides other leaves without killing them.
- New shells inherit the workspace directory, not an arbitrary live shell `cd`.
- Extra native window layouts save separately under `windows/<uuid>.json`; they
  are not automatically reopened on next application launch. Root-window layout
  restoration is tested. This does not change the existing root state path.
- No browser/cloud/notification features, new terminal parser, or new renderer.

## Changed files

- `crates/layout/src/lib.rs`
- `crates/workspace/src/lib.rs`
- `crates/keybindings/src/lib.rs`
- `crates/config/src/lib.rs`
- `crates/app/src/main.rs`, `crates/app/src/tests.rs`, `crates/app/Cargo.toml`
- `crates/terminal/src/lib.rs`, `crates/pty/src/lib.rs`
- `crates/ui/src/lib.rs`
- `crates/persistence/src/lib.rs` (tests)
- `Cargo.lock` (direct app TOML dependency)
- `README.md`, `config.example.toml`, architecture/validation/session docs

## Launch

```sh
cargo run --release
```

Suggested local check: run `echo A; echo $$`, Cmd+D, run `echo B; echo $$`,
Cmd+Shift+D, run `echo C; echo $$`. Confirm three PIDs and simultaneous panes;
move focus with Option+Cmd+arrows, drag the vertical/horizontal dividers, close
one pane with ×, and switch workspaces away/back before quitting and relaunching.
