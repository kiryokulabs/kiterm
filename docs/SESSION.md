## Goal
Build the actual native Rust Kiterm M1 terminal on macOS, with live PTYs,
workspace/tab management, native GPU UI, configurable actions and persistence.

## Instructions
- Rust application code only; winit/wgpu, portable-pty, alacritty_terminal.
- Minimal abstractions, no webview, no external terminal UI, no fake functionality.
- Do not claim build/run/test success without executing it.
- Prefer codebase-memory MCP for code discovery; project is indexed as
  Applications-MAMP-htdocs-kiterm.

## Discoveries
- Repository initially empty; host macOS 26.3 / Rust 1.89.
- Cargo cannot resolve index.crates.io; required dependencies are not cached.
- eframe 0.32.3 uses winit 0.30.12/wgpu 25. Disabling its defaults also disables
  native GPU backends; explicit wgpu Metal/Vulkan/GLES/WGSL features were added.
- Terminal keys must bypass egui focus traversal; raw_input_hook isolates them
  while modal text editors still receive egui input.
- Engram mem_* tools are unavailable; this file and the graph ADR preserve context.

## Accomplished
- Implemented eleven meaningful workspace crates with native launch and rendering,
  PTY/emulator integration, session identity/lifecycle, workspace/tab UI and actions.
- Added validated config, versioned atomic state, shell controls, selection/paste,
  layout model, tests including opt-in real PTY/vim/top tests.
- Added README, example config, architecture/validation docs and local bundle script.
- Formatting and no-dependency manifest metadata checks passed.
- Cargo check/test/Clippy/run attempted but blocked at dependency resolution.

## Next Steps
- Obtain registry network access, compile, fix any API/type/MSRV issues, retain lockfile.
- Run all tests, Clippy and opt-in PTY tests; launch in macOS desktop session.
- Execute docs/VALIDATION.md checklist and build/test .app bundle.
- Do not label M1 complete until compile/native acceptance succeed.

## Relevant Files
- Cargo.toml — workspace, dependency versions, GPU backend features.
- crates/app/src/main.rs — native app, session map, action dispatch, UI integration.
- crates/app/src/input.rs — shell control and application-key encoding.
- crates/{workspace,layout}/src/lib.rs — serializable structure and management.
- crates/{pty,terminal}/src/lib.rs — PTYs, parser threads, snapshots and lifecycle.
- crates/{renderer,ui}/src/lib.rs — terminal cells and workspace/tab chrome.
- crates/{config,keybindings,persistence,platform}/src/lib.rs — supporting behavior.
- crates/terminal/tests/pty.rs — real interactive PTY integration tests (not run).
- docs/VALIDATION.md — honest verification status and remaining acceptance checklist.
- scripts/bundle-macos.sh — optional release bundle and ad-hoc signing.

---
## Goal
Clarify what remained after the user successfully ran `cargo run --release`.

## Discoveries
- User confirms release launch opens the terminal; dependencies are now available offline.
- Real PTY `top` test cannot run in this sandbox: `zsh: operation not permitted: top`.
  User shell startup plugins also report restricted home-directory writes.

## Accomplished
- `cargo test --workspace --offline`: passed, 9 unit tests; 3 opt-in PTY tests ignored.
- `cargo clippy --workspace --all-targets --offline -- -D warnings`: passed.
- Explicit PTY integration run: shell commands/resize/independent sessions passed;
  interactive vim input and primary-screen restoration passed; top test failed
  because the sandbox refuses top execution, not because of an observed rendering bug.
- No application source changed during this follow-up.

## Next Steps
- Verify native GUI shortcuts, copy/paste, workspace/tab switching and restart restoration.
- Verify top outside the sandbox; optional .app bundle remains untested.

## Relevant Files
- crates/terminal/tests/pty.rs — real PTY acceptance tests run in this follow-up.
- docs/SESSION.md — current results; older initial-build blocker is now superseded.

---
## Goal
Make the add, close, and sidebar icons much more minimal.

## Instructions
User prefers much more minimal UI icons, including +, close, and sidebar collapse.

## Discoveries
- The existing controls used framed egui buttons and a hamburger sidebar glyph.

## Accomplished
- Made workspace/tab + and tab × buttons borderless with muted glyphs.
- Replaced the sidebar hamburger with a muted directional ‹/› chevron.
- Preserved actions, tooltips, and surrounding layout; no new helpers/dependencies.
- UI crate compiles; its test command and Clippy pass (no UI tests are defined).

## Next Steps
- User can inspect the visual result after restarting with cargo run --release.

## Relevant Files
- crates/ui/src/lib.rs — minimal icon-only controls.

---
## Goal
Extend the existing native Rust terminal with real nested split panes and local
cmux-compatible macOS shortcuts, without replacing working components.

## Instructions
- Keep existing workspace/tab/session management and minimal borderless icons.
- Every new pane must have its own PTY/emulator/process; no cloned visuals.
- Inspect official cmux defaults, explicitly resolve Ctrl+Shift+H ambiguity.
- Do not claim native/manual behavior without actual verification.

## Discoveries
- Cmd+D/Cmd+Shift+D had no actions or bindings. Existing input routing already
  dispatched before the shell and rejected unhandled Cmd input; it was not a
  terminal-first routing bug. The tree/rendering foundation existed but lacked edits.
- Current official cmux source binds Ctrl+Shift+H to resize-left; Cmd+Shift+H flashes.
- Persisted preferences contain the old complete default shortcut list. Only an
  exact legacy-default match should upgrade, not user-customized bindings.
- Per-key modifiers are required when normal text and a Cmd shortcut coalesce in
  one frame; final-frame modifiers can otherwise discard preceding text.
- Hold the emulator mutex across kernel/grid resize so SIGWINCH output cannot be
  parsed against stale dimensions.
- This checkout had no actual new-window/settings handlers despite task context;
  native eframe viewports and TOML settings/reload were added, not a new framework.
- Engram mem_* tools remain unavailable. Repository docs preserve this context.

## Accomplished
- Extended existing Layout with splitting/removal/collapse, UI-free geometry,
  spatial neighbors, minimum-aware resizing, four-way resize and equalization.
- Added Tab focus/removal/zoom and optional workspace description fields; old JSON
  remains compatible. Split PTY creation is transactional before tree commit.
- Added draggable dividers, pane close buttons, focus/flash borders, independent
  cursor/focus notifications, zoom, cached PTY/grid sizing and persistent ratios.
- Added configurable action/default shortcut handlers for requested app/window,
  workspace, tabs and panes; preserved Cmd+W as tab close and shell control keys.
- Added native extra windows with independent sessions, close/quit/fullscreen
  commands, validated settings editor, and config propagation without PTY restart.
- Automated checks: formatting, workspace check, 29 workspace tests, strict
  all-target Clippy and release build passed. Two explicit existing PTY tests
  (shell/resize/independence and interactive Vim) passed; top excluded.
- Tests exercise real independent PIDs, normal/control input, splits, workspace
  switching/background output, mouse drag/focus/close, stty/grid agreement,
  persistence/fresh-process restore, failed-spawn rollback and clean shell reaping.
- Release process launched using isolated /tmp config/state. Native macOS XPC
  warnings occurred; display capture and System Events access failed. Process was
  stopped using execution-tool Ctrl+C. Visible window/manual behavior NOT verified.
- Full implementation/test/limitations report: docs/SPLIT_PANES.md.

## Next Steps
- Await user's local native check requested asynchronously: Cmd+D right,
  Cmd+Shift+D down, Option+Cmd+arrows focus, divider dragging and pane close.
- Verify native clipboard/settings/fullscreen/multi-window close/quit and restart.
- Extra-window state files save separately but are not automatically reopened.
- Do not mark full native acceptance complete until local checks are confirmed.

## Relevant Files
- crates/layout/src/lib.rs — tree edits, geometry, navigation/resize limits, tests.
- crates/workspace/src/lib.rs — pane operations, optional zoom/description, tests.
- crates/keybindings/src/lib.rs — new actions/defaults, Option/camelCase aliases.
- crates/config/src/lib.rs — exact legacy-default upgrade and configuration tests.
- crates/app/src/main.rs — native app integration, pane widgets/actions/windows/settings.
- crates/app/src/tests.rs — headless egui + real PTY integration/regression tests.
- crates/terminal/src/lib.rs — process ID, focused state and synchronized resize.
- crates/pty/src/lib.rs — process ID and reaping/independent-session lifecycle test.
- crates/ui/src/lib.rs — viewport-scoped IDs, description menu/tooltip, existing icons.
- crates/persistence/src/lib.rs — split/legacy optional-field persistence tests.
- crates/app/Cargo.toml, Cargo.lock — app uses existing TOML dependency directly.
- README.md, config.example.toml, docs/{SPLIT_PANES,ARCHITECTURE,VALIDATION}.md — usage/report.

---
## Goal
Correct pane resize shortcuts to the user's requested Ctrl+Cmd+arrows.

## Instructions
- Resize with Ctrl+Cmd+Left/Right/Up/Down, not Ctrl+Shift+H/J/K/L.
- Keep Option+Cmd+arrows for pane focus.

## Discoveries
- Previously persisted shipped defaults must also migrate or existing installs
  would retain the old resize shortcuts. Explicit/custom bindings must not change.
- Engram mem_* tools remain unavailable; recording the preference here.

## Accomplished
- Updated the four default resize bindings and dispatch regression assertions.
- Added exact-match migration of the previous split-era default list while
  preserving custom keybindings; retained migration of initial M1 defaults.
- Updated current README, configuration example and split-pane documentation.
- Workspace tests, strict all-target Clippy, formatting and release build passed.

## Next Steps
- Restart with cargo run --release to use the new defaults.
- Explicit custom TOML bindings remain user-controlled and are not overwritten.

## Relevant Files
- crates/keybindings/src/lib.rs — Ctrl+Cmd+arrow defaults and assertions.
- crates/config/src/lib.rs — persisted-default migration and regression test.
- README.md, config.example.toml, docs/SPLIT_PANES.md — current shortcuts.

---
## Goal
Bind Ctrl+D to close the focused pane.

## Instructions
User explicitly wants Ctrl+D for pane closing, overriding its usual shell EOF role.

## Discoveries
- Existing ClosePane action already preserves a one-pane tab and reconciles PTYs.
- Earlier shipped defaults (both resize binding variants) need exact-match upgrades
  to add Ctrl+D; custom TOML/persisted bindings must remain untouched.
- Engram mem_* tools remain unavailable; this file records the preference.

## Accomplished
- Added Ctrl+D -> ClosePane in the central defaults; kept Cmd+D split unchanged.
- Migrated prior shipped defaults without overriding customized shortcut lists.
- Updated dispatcher tests and real-PTY app tests to close via Ctrl+D, including
  the last-pane no-op. Ctrl+C/Ctrl+Z remain unbound shell controls.
- Updated current shortcut documentation and configuration example.
- Workspace tests, strict all-target Clippy, formatting and release build passed.

## Next Steps
- Restart with cargo run --release to use the updated defaults.
- Ctrl+D leaves the last pane open; Cmd+W closes its tab (existing invariant).

## Relevant Files
- crates/keybindings/src/lib.rs — Ctrl+D binding and dispatch tests.
- crates/config/src/lib.rs — exact shipped-default migrations/tests.
- crates/app/src/tests.rs — keyboard-driven close and last-pane regression coverage.
- README.md, config.example.toml, docs/SPLIT_PANES.md — new shortcut/EOF behavior.

---
## Goal
Replace pane focus outlines/global terminal tabs with pane-local terminal tabs
and path headers, following the user's reference screenshot.

## Instructions
- No pane focus border.
- Each pane can contain multiple independent terminal sessions.
- Cmd+T creates a terminal in the same focused pane.
- Every pane has a header showing actual working paths; remove global Terminal 1/2 bar.
- Keep icons minimal and preserve Ctrl+Cmd+arrow resizing / Ctrl+D pane closing.

## Discoveries
- Existing layout tabs each owned a split tree; the requested hierarchy requires
  moving that tree to Workspace and giving each Pane its own Vec<Tab>/active ID.
- Pane IDs must remain distinct from terminal IDs: geometry/focus vs session ownership.
- macOS libc provides proc_pidinfo(PROC_PIDVNODEPATHINFO) and proc_vnodepathinfo:
  pvi_cdir.vip_path yields a live shell directory without prompt/title parsing.
  Own-process and child-shell-after-cd tests pass inside this environment.
- Old global layouts cannot all remain workspace tab groups once that UI is gone.
  Migration retains active geometry, folds other terminals into its focused pane,
  and keeps the entire old state as state.v1.json before atomic replacement.
- Engram mem_* tools remain unavailable; decisions/preferences recorded here.

## Accomplished
- Workspace → layout/panes → local terminal tabs, with independent PTY/emulator
  per terminal ID; hidden sessions remain alive.
- Cmd+T/+ creates a terminal in the focused pane using its current directory.
- Local header path tabs support clicking, switching, closing, and existing tab keys.
- Every pane has a 26-point minimal header. Focus/flash affects only header fill;
  no terminal-area border. Global Terminal 1/2 bar removed; sidebar control retained.
- Working directories refresh via isolated native API once per second and before
  creating a new terminal; last-known directories persist for fresh-shell restore.
- Schema 2 migration with original-state backup, all-terminal preservation and
  active-layout retention; corrupt/future state never overwritten.
- Formatting, workspace check, 34 automated tests, strict all-target Clippy and
  release build pass. Two explicit shell/Vim PTY tests also pass; top excluded.
- Headless UI paint/mouse tests cover header +, path-tab selection, terminal ×,
  every-pane path labels, no global bar, and no pane focus outline.
- Real PTY tests cover per-pane tab isolation/PIDs/input, hidden output, local
  shortcut navigation, multiple-tab restoration, resize, failed-spawn rollback,
  actual cd path changes and new-shell directory inheritance.

## Next Steps
- Restart with cargo run --release and inspect native appearance locally.
- Native visual acceptance is not claimed: previous sandbox display access failed.
- Live directory lookup is currently macOS-only; failed/unsupported lookups retain
  startup/last-known paths. Extra native windows still do not auto-reopen on restart.

## Relevant Files
- crates/workspace/src/lib.rs — Workspace layout + Pane-local Tab records/operations.
- crates/app/src/main.rs — session IDs/routing, local actions, headers, path refresh.
- crates/app/src/tests.rs — real PTY/headless UI regression tests for new hierarchy.
- crates/ui/src/lib.rs — sidebar-only chrome, pane-local path/tab headers.
- crates/platform/src/lib.rs, Cargo.toml — isolated native process-directory lookup.
- crates/persistence/src/lib.rs, Cargo.toml — schema 2, v1 migration/backup/tests.
- Cargo.lock — existing libc/chrono/layout dependencies declared by their consumers.
- README.md, config.example.toml, docs/PANE_TABS.md — current usage/migration/status.
- docs/{SPLIT_PANES,ARCHITECTURE,VALIDATION}.md — pointers marking older hierarchy historical.

---
## Goal
Require confirmation before closing a whole workspace.

## Instructions
User wants a safety modal for entire-workspace closure; keep existing/configured
shortcuts unchanged (user describes Ctrl+W as their workspace-close shortcut).

## Discoveries
- Workspace CloseWorkspace action and closing the final terminal were the two
  application paths calling manager.close; both need the same confirmation guard.
- A real egui Modal blocks background input; Cancel should have initial keyboard
  focus to prevent an accidental Enter from confirming a destructive action.
- Engram mem_* tools are unavailable; recording the safety preference here.

## Accomplished
- Added pending target UUID + initial Cancel focus state and a true modal naming
  the workspace, warning about process termination and offering Cancel/Close.
- No sessions or workspace metadata are removed until explicit confirmation.
- Escape, Cancel and initially focused Enter cancel safely. Confirm closes only
  the stored target, reconciles its PTYs and saves state; other workspaces survive.
- Closing an ordinary terminal/pane remains unchanged; final-terminal workspace
  closure also prompts. No shortcut definitions or window/quit handling changed.
- 37 workspace tests passed; check, formatting, strict Clippy and release build pass.
- Three added real-PTY/headless tests cover cancellation, keyboard default safety,
  blocked Cmd+T, confirmation cleanup/persistence and final-terminal protection.

## Next Steps
- Restart with cargo run --release and inspect native modal appearance locally.

## Relevant Files
- crates/app/src/main.rs — centralized workspace-close request/modal and input guard.
- crates/app/src/tests.rs — confirmation/cancellation/lifecycle regressions.
- README.md, docs/PANE_TABS.md — documented workspace-close safety behavior.

---
## Goal
Show the insufficient-split-space message as a reusable bottom-center toast.

## Instructions
- Only the “Not enough room to split...” message changes presentation now.
- No Dismiss button; disappear automatically after 3 seconds.
- Make the toast style reusable for future user-facing messages.

## Discoveries
- Capacity guards previously returned anyhow errors routed into the persistent
  bottom error panel. Other errors must keep that existing route unchanged.
- A floating, non-interactive egui Area avoids reducing terminal dimensions.
- Toast expiry must schedule its own repaint instead of depending on PTY output.
- Engram mem_* tools are unavailable; preference/decision recorded here.

## Accomplished
- Added reusable kiterm_ui::Toast with generic message text, bottom-center style,
  three-second context-clock expiry and a scheduled expiry repaint.
- Added one optional toast per App/native window; no queue, severity system,
  dependencies or notification framework. Replacement resets its lifetime.
- Insufficient split space sets the toast and leaves the layout/sessions intact;
  unrelated errors continue using their prior presentation.
- 39 workspace tests, formatting, workspace check, strict all-target Clippy and
  release build passed. New tests cover exact 3-second expiry/replacement,
  center-bottom placement, no Dismiss, no reserved panel space, both split
  directions and preserving the original process/layout.

## Next Steps
- Restart using cargo run --release to inspect the native toast visually.

## Relevant Files
- crates/ui/src/lib.rs — reusable Toast component and lifetime test.
- crates/app/src/main.rs — capacity guard and per-window toast lifecycle.
- crates/app/src/tests.rs — headless paint/layout/process regression test.
- README.md, docs/PANE_TABS.md — current test count and toast usage.

---
## Goal
Add Cmd+Shift+T to reopen the last closed pane or workspace.

## Instructions
- Preserve existing shortcuts and close confirmation; minimal Rust changes.

## Discoveries
- Engram tools unavailable; session context persisted here instead.
- Closed PTYs cannot resurrect jobs; restoring metadata launches fresh shells.

## Accomplished
- Added ReopenLastClosed action/default and shipped-default configuration upgrade.
- Added per-window metadata-only LIFO history and transactional PTY recreation.
- Pane restore preserves exact layout when unchanged, otherwise retains edits and
  inserts the restored pane beside the current focus. Workspace restore retains order.
- cargo check --workspace --offline passes; tests and final validation pending.

## Next Steps
- Add closure/reopen regression tests, validate workspace/release, update docs.

## Relevant Files
- crates/app/src/main.rs — closure snapshots and transactional reopening.
- crates/keybindings/src/lib.rs — action and default shortcut.
- crates/config/src/lib.rs — previous-default migration.

## Final Validation — Reopen last closed

## Goal
Deliver Cmd+Shift+T for the last closed pane or workspace.

## Instructions
- Keep closure confirmation and existing shortcuts; no new dependencies.

## Discoveries
- macOS process-directory lookup canonicalizes /var to /private/var; metadata
  comparisons must refresh live directories before taking the expected snapshot.
- Custom TOML shortcut arrays must remain untouched; only exact shipped defaults
  receive the added shortcut automatically.
- Engram mem_* tools remain unavailable; this file is the persistence fallback.

## Accomplished
- Added configurable ReopenLastClosed (reopen_last_closed / reopenLastClosed),
  Cmd+Shift+T by default, with repeated-key suppression and central dispatch.
- Confirmed workspace and successful pane closes append per-window LIFO metadata.
  Canceling or closing an ordinary local terminal does not append a history item.
- Restores workspace order/metadata, nested geometry, pane-local tabs and focus;
  all restored terminals get fresh PTYs. Existing sessions keep their processes.
- Pane restore preserves later layout edits, reattaching beside current focus.
- Shell startup failures leave the application/history unchanged for retry.
- 44 workspace tests passed, 3 older opt-in PTY tests ignored. Formatting,
  workspace check, strict all-target Clippy and release build passed offline.
- No native visual/manual shortcut testing performed in this session.

## Next Steps
- Restart cargo run --release and try closing/reopening panes and workspaces.
- History is per running window only; terminated jobs/buffers are not recovered.

## Relevant Files
- crates/app/src/main.rs — closure history and transactional session restoration.
- crates/app/src/tests.rs — five real-PTY restore/confirmation/failure tests.
- crates/keybindings/src/lib.rs — action, default and dispatch regression.
- crates/config/src/lib.rs — exact previous-default migration and tests.
- README.md, docs/PANE_TABS.md, config.example.toml — shortcut and limitations.
