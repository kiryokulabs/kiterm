# Pane-local terminals and path headers

The workspace now owns the existing split layout and its panes. Each pane owns
one or more terminal tabs and an active terminal ID. Live sessions are keyed by
terminal-tab ID; pane IDs identify geometry/focus only. PTYs, emulators, rendering,
spatial navigation, resizing and native windows retain their existing components.

## UI and shortcuts

- Every pane, including a single-pane workspace, has a compact path/tab header.
  Each terminal tab has its own thin border around a terminal icon and path, with
  inner padding and a gap between tabs. Each tab is at most 240 logical pixels
  wide (less in narrow panes); long labels ellipsize on one line while the tooltip
  retains the complete path. Its icon matches the hover new-terminal
  action. The surrounding terminal surface does not gain a focus outline.
- No workspace-wide “Terminal 1 / Terminal 2” bar remains.
- Focus uses a 2px top line above only the selected terminal tab in the focused
  pane, not across the header row. Its color follows the theme foreground; all
  headers share the same background. Flash briefly accents that tab line.
- Cmd+T / hover-only new-terminal icon opens a fresh shell in that pane, inheriting its selected
  terminal's current directory. The split layout and other panes do not change.
- Header hover reveals three small vector icons: new terminal, split right (Cmd+D)
  and split down (Cmd+Shift+D). Actions target that header's pane, even if another
  pane has keyboard focus. The strip reserves its space while hidden to avoid
  layout jumps. No persistent + or × buttons remain; pane closing is also in the
  existing context menu.
- Header path labels select local terminals. Cmd+Shift+[ / ], Ctrl+Tab /
  Ctrl+Shift+Tab and Ctrl+1–9 also operate within the focused pane.
- Cmd+W closes one terminal. Closing its last terminal closes that
  pane, or requests workspace-close confirmation if it was the final pane.
- Ctrl+D still closes a pane and all its terminals. Ctrl+D refuses to
  remove the final pane; Cmd+W can close its final terminal/workspace.
- Cmd+Shift+T reopens the last closed pane or confirmed workspace (last closed,
  first reopened). Workspace order, names, paths, tabs, focus and layout are kept.
  Pane geometry is restored exactly unless it has since been edited; in that case
  the pane is attached to the right of the current focus without discarding edits.
  Restored terminals launch fresh shells; terminated jobs and screen contents are
  not recovered. History is per window and lasts only until that window closes.
  Ordinary local-terminal closures and canceled confirmations do not enter this
  pane/workspace history. Empty history is a no-op; failed shell startup can retry.
- Switching terminals, panes or workspaces never kills hidden sessions.
- The sidebar toggle moved into the sidebar; a narrow reveal control remains
  when it is collapsed. There is no replacement global terminal toolbar.

## Actual paths

On macOS, `platform::process_directory` reads each shell PID's current working
directory through libc's `proc_pidinfo(PROC_PIDVNODEPATHINFO)` and
`proc_vnodepathinfo.pvi_cdir.vip_path`. No prompt/title parsing, custom ANSI parser,
Swift, shell hooks or `lsof` subprocess polling is used. The platform-specific
API is isolated in `crates/platform/src/lib.rs`.

Headers refresh at most once per second, with a forced refresh before opening a
local terminal or splitting a pane. Right/down splits inherit the selected
terminal's live directory, not the workspace root, including header actions on a
pane without keyboard focus. Home paths are abbreviated to `~`; the tooltip contains the full
path. The selected tab and every background terminal have their own directory.
Last-known paths persist for fresh-shell restoration. If process lookup is denied
or the process has exited, its last-known/startup path is retained. Live lookup is
also supported on Linux through /proc/<pid>/cwd; unavailable/denied lookups retain
last-known paths. Other platforms retain their known paths. Linux runtime has not
been validated in this macOS environment.

API reference: [Apple's proc_info definitions](https://github.com/apple-oss-distributions/xnu/blob/main/bsd/sys/proc_info.h).

## Saved-state migration

Schema 2 stores `Workspace → layout + panes → tabs`. Version 1 states migrate on
startup, after validation, with the original preserved as `state.v1.json` beside
`state.json` before atomic replacement. The active old global tab's split geometry
and focused pane are preserved. Terminals from inactive global tabs, including
those previously in splits, become additional local tabs in the focused pane.
No terminal is dropped; old inactive split geometries remain in the backup.
Names, workspace directories, timestamps, descriptions and preferences are kept.
As before, restart creates fresh processes rather than restoring running jobs.

## Validation

- `cargo fmt --all -- --check`: passed.
- `cargo check --workspace --offline`: passed.
- `cargo test --workspace --offline`: **84 passed**, 5 opt-in PTY tests ignored.
- `cargo clippy --workspace --all-targets --offline -- -D warnings`: passed.
- `cargo build --release --offline`: passed.
- Explicit shell/resize and interactive Vim PTY tests: **2 passed**; top excluded
  because of the previously recorded sandbox restriction.

Real-PTY app tests cover multiple tabs without changing pane count/layout,
independent shell PIDs and output, hidden-session survival, input routing, local
keyboard selection/closing, split resizing, all-terminal pane closure and fresh
process restoration. Native macOS tests verify both process-directory lookup and
header metadata after an actual `cd`, including new-shell directory inheritance.
Headless egui mouse/paint tests verify hover-only local new-terminal/split actions,
clickable path tabs, keyboard closing, headers in every pane, no global terminal
bar and a foreground-colored top focus line without an active-header fill.
Migration tests verify backup integrity, all-terminal retention, active geometry,
atomic schema-2 round trips and corrupt/future-state protection.

These are automated/headless event/paint checks, not a native visual screenshot
acceptance claim. The execution sandbox's display access was unavailable in the
previous launch attempt. Inspect the updated native UI locally with:

```sh
cargo run --release
```

## Workspace close confirmation

Workspace-close actions (regardless of configured shortcut or sidebar entry) and
closing the final terminal request a true modal before removing anything. The
modal names its target workspace and warns that running processes will terminate.
Cancel, Escape, Enter with the initially focused Cancel button, or a backdrop click
leave sessions alive. Only explicit confirmation removes the requested workspace,
cleans up its PTYs and saves the remaining state. Ordinary terminal/pane closes
keep their existing behavior; window-close/quit behavior is unchanged.

Headless/real-PTY tests verify cancellation, default keyboard safety, blocked local
shortcuts, final-terminal protection, confirmed cleanup and unaffected workspaces.
No keyboard shortcut definitions were changed.

## Reusable toast notification

Only the insufficient-split-room message uses a bottom-center toast, with no
Dismiss button or reserved bottom-panel space. It disappears after three seconds
and does not block terminal input. Other error presentations remain unchanged.
The reusable `kiterm_ui::Toast::new(ctx, message)` / `show(ctx)` component owns
the common style, positioning, duration and expiry repaint; each native window
keeps one optional toast. A new message replaces it and starts a new three-second
lifetime. Tests verify generic-message expiry, replacement, placement, unchanged
terminal geometry and both split directions without allocating extra sessions.
