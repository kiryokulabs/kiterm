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

---
## Goal
Support the user's Oh My Zsh/Powerlevel10k appearance and portable Kiterm settings.

## Instructions
- Store Kiterm preferences in ~/.config/kiterm, with room for future settings.
- Reuse personal shell configuration without copying aliases/private machine data.
- Other users must be able to install the same portable prompt setup.

## Discoveries
- A real interactive login Zsh reports omz=1, p10k=1, nerdfont-complete already.
- Existing Kiterm preference is Menlo; Ghostty uses IosevkaTerm NF. Missing glyph
  support, not failure to read .zshrc, explains the absent prompt icons.
- Sandbox disallows writes to HOME and causes expected shell-plugin cache/history
  warnings during diagnostics. Do not edit real dotfiles from tools.
- Engram tools unavailable; this file records discoveries/decisions instead.

## Accomplished
- Chose a bundled Nerd Font fallback and installed-font aliases, preserving custom
  fonts. Config moves to XDG ~/.config/kiterm; old state remains in its original
  data directory and old explicit config is preserved/migrated without deletion.
- Plan: isolated Zsh startup forwarding personal dotfiles plus editable Kiterm
  zshrc/p10k preset. Optional explicit dependency installer; no automatic network
  downloads or vendoring personal shell config/dependencies.

## Next Steps
- Implement, test shell forwarding/fonts/config migration, then release build.

## Relevant Files
- crates/platform/src/lib.rs, crates/config/src/lib.rs — paths/config initialization.
- crates/renderer/src/lib.rs — embedded font fallback.
- crates/pty/src/lib.rs — scoped Zsh startup integration.

## Final Validation — Shell styling / XDG configuration

## Goal
Reuse personal Oh My Zsh/Powerlevel10k and offer portable Kiterm settings.

## Instructions
- Preferences live in ~/.config/kiterm (XDG_CONFIG_HOME/KITERM_CONFIG_DIR supported).
- Do not copy personal shell aliases, paths or credentials into the repository.

## Discoveries
- Personal OMZ and p10k were already loaded: real-PTY diagnosis and an explicit
  opt-in test confirm their functions exist. Menlo lacked prompt icon coverage.
- Iosevka's names include both IosevkaTerm NF and IosevkaTerm Nerd Font. Try the
  requested family before its alias; never silently pick an arbitrary OS fallback.
- Automatically writing all preferences into TOML would freeze runtime font-size
  and sidebar changes. Generated TOML only fixes the font; omitted fields merge
  with persisted preferences. Explicit user fields always win.
- Sandbox prevents writing real HOME; no user dotfiles or real config were edited.
  Engram mem_* tools unavailable; discoveries are persisted here instead.

## Accomplished
- Embedded unmodified Hack Nerd Font Mono 3.4.0 fallback, with original embedded
  license reproduced beside the font. Configured installed fonts keep priority.
- Added XDG settings initialization and legacy config migration (copy, not move),
  preserving custom files, runtime preferences, keybindings and existing state path.
  Explicit KITERM_CONFIG_DIR stays isolated from the normal legacy config.
- Added Zsh-only startup forwarding, preserving custom ZDOTDIR/startup order/logout,
  normal personal dotfiles and the already configured personal p10k prompt.
- Shipped editable Kiterm zshrc and a sanitized lean/Kanagawa-style p10k preset.
  Standalone binaries create these plus an optional installer in the config dir.
- Installer explicitly clones official shell libraries only on user request,
  without sudo, dotfile edits, automatic updates, or app-initiated downloads.
- 50 workspace tests passed; 4 opt-in PTY tests ignored by default. Explicit tests
  for shell/resize/independence, interactive Vim and existing OMZ/p10k: 3 passed.
- Formatting, workspace check, strict all-target Clippy, shell syntax, diff check
  and release build passed.
- Started the release executable with isolated /private/tmp config/state paths.
  Starter files were generated correctly and the process remained running until
  stopped; macOS XPC warnings occurred. No native visual acceptance claimed.

## Next Steps
- Restart cargo run --release to create ~/.config/kiterm and inspect the native
  font/prompt appearance. New users may run sh ~/.config/kiterm/setup-shell.sh.
- Optional network installation was not run (restricted DNS); actual installed
  libraries and fixture startup selection were tested instead.

## Relevant Files
- crates/platform/src/lib.rs — XDG/legacy paths and installed font family aliases.
- crates/config/src/lib.rs — config initialization, overlay parsing, assets/tests.
- crates/pty/src/lib.rs, crates/pty/Cargo.toml, Cargo.lock — Zsh startup environment.
- crates/renderer/src/lib.rs, assets/fonts/ — embedded Nerd Font/fallback and tests.
- crates/app/src/main.rs — initialize settings, merge reload, apply fonts.
- assets/shell/ — startup forwarding and portable editable shell/prompt presets.
- scripts/setup-shell.sh — explicit optional installer, embedded into the binary.
- crates/terminal/tests/pty.rs — existing user OMZ/p10k real-PTY regression.
- docs/SHELL_CONFIGURATION.md, README.md, config.example.toml — setup and limitations.

---
## Goal
Expose existing settings in the operating system's native menu bar.

## Instructions
- Settings must be mouse-accessible, not only reachable through keybindings.
- Use real macOS menus, not an egui imitation of the system menu bar.

## Discoveries
- winit already installs About/Services/Hide/Quit in the native application menu,
  but Kiterm never adds Settings or Reload Configuration to it.
- Existing objc2 0.6.5 / AppKit/Foundation 0.3.2 bindings are already transitive
  dependencies; direct macOS-only declarations can reuse them without a new
  menu toolkit or Swift. NSMenuItem targets are weak and need an owned lifetime.
- Engram tools unavailable; preference and implementation decision recorded here.

## Accomplished
- Chose to extend winit's existing menu with the two actual configuration actions,
  preserving native system entries and configurable keyboard dispatch.
- No fake theme/font preference panels; menu opens the existing settings editor.

## Next Steps
- Implement native targets/lifetime/wakeup and route clicks to the focused window.
- Validate native callbacks, configuration access and existing shortcut behavior.

## Relevant Files
- crates/platform/src/ — isolate AppKit menu integration.
- crates/app/src/main.rs — route menu commands through existing actions.

## Final Validation — Native settings menu

## Goal
Make configuration accessible with the mouse from the real macOS menu bar.

## Instructions
- Preserve existing native menu entries, shortcuts, sessions and window behavior.

## Discoveries
- winit initializes its NSMenu before app creation; extending its first submenu
  preserves About/Services/Hide/Quit. Set NSProcessInfo's name before winit starts
  so cargo-run menus identify the app as Kiterm rather than kiterm-app.
- AppKit NSMenuItem targets are weak; retain the Rust NSObject subclass and remove
  owned items before dropping it. Callback events wake egui instead of polling.
- OS menu tracking can temporarily omit viewport focus. Remember the last focused
  viewport and avoid routing settings into a hidden/closed root window.
- AppKit tests must run on the process main thread, so a separate harness-free,
  explicit opt-in integration target is used. No GUI requirement added to normal
  workspace tests. Engram tools unavailable; findings persisted here instead.

## Accomplished
- Added actual Settings… and Reload Configuration entries to the native Kiterm
  application menu. They use existing centralized OpenSettings/ReloadConfiguration
  actions, opening the current TOML editor rather than nonfunctional future panels.
- Menu key equivalents remain empty intentionally: configurable keybindings still
  run through the existing dispatcher, without stale native shortcut overrides or
  duplicate keyboard actions. Existing system menu items remain unchanged.
- macOS-only AppKit code stays in platform. Direct declarations reuse already
  resolved objc2/AppKit/Foundation versions; no Swift or extra menu framework.
- 53 workspace tests passed; 4 opt-in PTY tests remain ignored by default. Native
  AppKit test passed: real menu insertion, preserved existing entries, selector
  dispatch exactly once, idle-loop wakeup and cleanup. App tests cover settings,
  focused-window routing and hidden root fallback without restarting PTYs.
- Formatting, workspace check, strict all-target Clippy, release build and diff
  checks passed. An initial unused-import Clippy failure was fixed before rerunning.
- Release started with isolated /private/tmp config/data and remained running until
  stopped. macOS XPC warnings occurred; no visual/manual mouse acceptance claimed.

## Next Steps
- Restart cargo run --release and check Kiterm → Settings… with the mouse.
- Native global application menu is macOS-only; Linux keeps existing settings
  shortcuts for now. Full graphical settings/theme panels remain future work.

## Relevant Files
- crates/platform/src/menu.rs — native menu ownership, targets, queue and wakeup.
- crates/platform/src/lib.rs — exported menu API and native application naming.
- crates/platform/Cargo.toml, Cargo.lock — existing macOS binding dependencies/tests.
- crates/platform/tests/native_menu.rs — explicit main-thread real AppKit check.
- crates/app/src/main.rs — install menu and route commands to focused window.
- crates/app/src/tests.rs — three settings/window/session regression tests.
- README.md, docs/ARCHITECTURE.md, docs/PANE_TABS.md — usage/tests/platform scope.

---
## Goal
Implement real graphical settings for themes, fonts, UI and terminal behavior.

## Instructions
- Reuse native Settings menu and central TOML configuration; preserve live PTYs.
- Include presets/custom TOML themes, system appearance, installed font selection,
  spacing, separate UI font, sidebar/header/divider settings, cursor/scrollback,
  scrolling/resize speed, shell/directory, workspace confirmation and shortcuts.
- Focus remains header-only. No ligatures/advanced shaping in this milestone.

## Discoveries
- Current themes only affect panel fill; terminal ANSI/default colors and renderer
  selection/cursor colors are hardcoded. Proper themes must update terminal palette
  resolution as well as egui visuals and pane chrome.
- Alacritty 0.25.1 supports Term::set_options for live history/cursor defaults; no
  PTY restart is needed. Truecolor and OSC colors must remain application-owned.
- Engram tools unavailable; progress/decisions recorded here.

## Accomplished
- Chose staged graphical settings with a real font/color preview, validation and
  atomic Save and apply. Keep advanced TOML editing and existing config keys.
- Configuration stays UI-independent; terminal palette/options remain independent
  of configuration/UI crates. App coordinates updates across native windows.

## Next Steps
- Implement config/theme foundation, terminal/renderer options, UI and settings.
- Add automated coverage and run full Cargo/native/PTY validation.

## Relevant Files
- crates/config, terminal, renderer, ui, platform, app — existing responsibility split.

## Settings progress — configuration/rendering integrated
- Extended backward-compatible Config with real theme/font/UI/behavior fields,
  validation, atomic TOML save and example custom theme generation.
- Added complete palettes (Dark/Light/Midnight/Kanagawa/Catppuccin/System), scoped
  custom theme loading and hex-color serialization. Truecolor/OSC colors stay owned
  by terminal programs. Terminal crate takes palette/options, not UI configuration.
- Graphical settings use staged drafts, inline validation, defaults/cancel/save,
  Advanced TOML and the same rendering/font pipeline for previews.
- Live options update every existing/background terminal without restarting PTYs;
  workspace confirmation remains enabled by default and is explicitly configurable.
- Font selection uses installed families plus the embedded fallback. GUI click tests
  discovered egui ComboBox closes on any internal click by default: changed only
  font pickers to CloseOnClickOutside, closing explicitly after selecting a family,
  so the search box can actually be typed into. Regression test exercises this.
- Large padding/header settings increase minimum split dimensions; padding clamps
  safely when window compression makes a terminal too small. Fractional wheel
  movement accumulates per terminal so low scroll-speed settings remain usable.
- Config paths are stored per App for isolated tests; normal windows share the
  standard ~/.config/kiterm location. No user's real settings were written.

## Final Validation — Graphical configuration

## Goal
Deliver selectable themes/fonts and real UI/terminal behavior configuration.

## Instructions
- Settings accessible by the native macOS menu and existing configurable shortcut.
- Preserve live/background sessions, workspace/pane/tab lifecycles and header focus.
- No ligatures or unrelated terminal features; no writes to personal HOME in tools.

## Discoveries
- Themes require default/ANSI resolution in Session.snapshot and OSC color-query
  replies, not post-processing RGB cells: explicit application colors stay intact.
- Alacritty set_options updates history/cursor defaults without PTY recreation.
- Extra line/character spacing must drive both mouse selection and PTY dimensions.
- Font-picker search needs CloseOnClickOutside with explicit selection-close;
  click tests must distinguish its search text from an identically named result.
- egui windows need a sizing frame before paint-based GUI click tests. Preview
  font families must already exist on the first frame a Settings window opens.
- Large UI fonts need taller pane headers, wider controls and a viewport-relative
  Settings scroll area to keep Save accessible. Regression covers max font sizes.
- Explicit theme selection without a colors table must clear saved color overrides;
  otherwise changing presets in TOML can appear ineffective after JSON restoration.
- Engram mem_* tools unavailable; this document persists findings/decisions.

## Accomplished
- Added Appearance, Fonts, Interface, Behavior, Shortcuts and Advanced TOML sections.
  Staged drafts, preview, reset, cancel, validation and atomic Save and apply work.
  Reopening Settings does not discard its current unsaved draft.
- Included Kiterm Dark/Light, Midnight, Kanagawa, Catppuccin Mocha and system theme.
  Added real terminal/UI color pickers, 16 ANSI colors and custom TOML themes.
  First launch generates themes/example.toml; invalid/deleted themes remain
  recoverable via Settings. Manual overrides explicitly take precedence.
- Added installed-font search, embedded fallback, independent interface family/size,
  real renderer-based Unicode/icon/color/cursor preview and cell spacing controls.
- Added sidebar/header text sizing, width/visibility, compact/comfortable spacing,
  padding, divider width, full/home-abbreviated paths and dynamic pane minimums.
- Added cursor shape/blink with idle repaints, live scrollback limit, fractional
  wheel-speed accumulation, keyboard resize step, default shell/directory and
  explicit workspace-close confirmation toggle (default remains safe/enabled).
- Added shortcut add/remove/action selection/reset with central Dispatcher conflict
  validation. Existing shell control input and configured bindings remain intact.
- Changes update every window/background Session's palette/options with unchanged
  PIDs. Shell changes only affect new sessions; no restart is performed by Save.
- Old flat config/theme names and version-2 JSON states remain compatible; optional
  fields use defaults. Config path is per App, allowing isolated GUI save tests.
- 69 workspace tests passed, 4 older opt-in PTY tests ignored by default. Explicit
  shell/resize/independence, interactive Vim and installed OMZ/p10k tests: 3 passed.
  Real main-thread AppKit menu/callback/wakeup/cleanup check passed.
- cargo fmt/check, strict all-target Clippy, release build and diff checks passed.
  Fixed reported build/Clippy/test errors rather than leaving failed validation.
- Launched final release with isolated /private/tmp config/data. Starter custom
  theme was generated and process stayed running until stopped; macOS XPC warnings
  occurred. This is not a claim of visual/manual desktop acceptance.

## Next Steps
- Restart cargo run --release; review native Settings visually using the new
  docs/VALIDATION.md checklist at normal and large sizes on the desktop.
- Linux execution, ligatures/advanced shaping and external theme/config watchers
  remain untested/unimplemented. Only workspace-close confirmation is configurable;
  pane/tab/window/application-close semantics are intentionally unchanged.

## Relevant Files
- crates/app/src/settings.rs — graphical staged editor and actual font/cell preview.
- crates/app/src/main.rs — config application, live sessions/colors/UI and persistence.
- crates/app/src/tests.rs — real-PTY GUI click/save/cancel/theme/metrics regressions.
- crates/config/src/{lib,theme}.rs — options, colors/presets/custom files, atomic save/tests.
- crates/terminal/src/lib.rs — UI-independent palette/options and history/cursor tests.
- crates/renderer/src/lib.rs — themed selection/cursor, cell spacing and UI font isolation.
- crates/ui/src/lib.rs, crates/ui/Cargo.toml — configurable sidebar/path headers/dividers.
- crates/platform/src/lib.rs — installed font-family enumeration.
- docs/SETTINGS.md, config.example.toml — complete settings schema/usage/limitations.
- README.md, docs/PANE_TABS.md, docs/SHELL_CONFIGURATION.md, docs/VALIDATION.md — updated usage/testing.

---
## Goal
Add configurable real terminal background opacity through Settings.

## Instructions
- User wants to see windows/desktop behind the terminal, not a color-only effect.
- Preserve text readability and existing settings/session behavior.

## Discoveries
- Window builders currently disable compositor transparency; eframe's default GPU
  clear color is also partly opaque. Both must change, not only cell colors.
- Terminal background is painted by CentralPanel, renderer rect fill, and default
  cells. Alpha on these stacked layers would yield the wrong effective opacity.
- eframe 0.32.3 selects a transparency-capable wgpu alpha mode from the ROOT
  viewport's transparent flag. Request it at creation for root and extra windows
  so opacity can change without rebuilding windows or PTYs.
- Engram tools unavailable; discovery and decisions persisted here instead.

## Accomplished
- Chose one translucent default-background layer in the content panel. Renderer
  paints text/cursor/selection and non-default application backgrounds on top.
  Interface controls and text remain opaque; explicit app background colors retain
  their existing opacity, matching default-background transparency semantics.

## Next Steps
- Add validated opacity field and Appearance slider/preview, transparent windows,
  zero-alpha framebuffer clear, tests, docs and release/native smoke validation.

## Relevant Files
- crates/config/src/lib.rs — persisted opacity and validation.
- crates/app/src/{main,settings}.rs — OS transparency and graphical setting.
- crates/renderer/src/lib.rs — avoid redundant opaque/default background layers.

## Final Validation — Terminal opacity

## Goal
Provide actual desktop-visible terminal background transparency through Settings.

## Instructions
- User prefers a slightly translucent terminal; expose a control rather than
  imposing a new default. Keep text and application controls readable.

## Discoveries
- Enabling a transparent OS window is necessary but insufficient: eframe's default
  clear color and redundant default cell backgrounds would still hide the desktop.
- One translucent CentralPanel background plus skipped default cell fills prevents
  opacity compounding; renderer continues painting non-default backgrounds normally.
- eframe requests transparency-capable wgpu surfaces from the root viewport flag,
  so both initial/native child builders enable transparency even at 100% opacity.
- Engram mem_* tools unavailable; persistence falls back to this document.

## Accomplished
- Added background_opacity (0–1, finite, default 1) to persisted TOML/JSON-compatible
  Config, with old-state/default/roundtrip/invalid-value coverage.
- Added Appearance's 0–100% Terminal background opacity slider and checkerboard
  preview. Cancel preserves the active value; Save and apply persists/reloads it
  and shares it across existing windows without recreating shells or windows.
- Enabled transparent native window creation and zero-alpha GPU clears. Removed
  opaque renderer underlays/default cell repaints; text, selection, cursor, sidebar,
  headers and settings remain opaque. Non-default app backgrounds remain opaque.
- 74 workspace tests passed, 4 existing opt-in PTY tests ignored by default.
  New tests cover RGBA endpoints, default-layer composition, opaque foregrounds,
  zero GPU clear, graphical staging/save/reload and live PTY preservation.
  Existing cross-window test also verifies opacity propagation with original PIDs.
- Formatting, check, strict all-target Clippy, release build and diff checks passed.
- Started release at opacity 0.85 with isolated /private/tmp config/state and /bin/sh;
  process stayed running until stopped. macOS XPC warnings occurred. This does not
  establish native compositor/visual desktop acceptance; user desktop check remains.

## Next Steps
- Restart cargo run --release, then Settings → Appearance → Terminal background
  opacity; try 85% with another window behind it, save, test extra windows/restart.
- Check docs/VALIDATION.md. No blur/vibrancy or translucency of non-default app
  backgrounds added; unsupported GPU/compositor transparency can remain opaque.

## Relevant Files
- crates/config/src/lib.rs — field/default/validation/serialization regression.
- crates/app/src/main.rs — transparent root/child windows, clear color and one base layer.
- crates/app/src/settings.rs — percentage slider and checkerboard opacity preview.
- crates/renderer/src/lib.rs — RGBA helper and no opaque default-background repaints.
- crates/app/src/tests.rs — compositing, staging/save/reload and cross-window tests.
- config.example.toml, docs/SETTINGS.md, docs/VALIDATION.md — usage/limits/checklist.
- README.md, docs/PANE_TABS.md — current settings description and test count.

---
## Goal
Add a thin, colorful system-metrics footer with CPU/GPU/RAM/disk and local time.

## Instructions
- Real metrics, not decorative/fabricated percentages. Include compact graphs.
- GPU is optional: missing/unsupported driver statistics must show unavailable.
- Preserve terminal sessions, transparency, workspace layout and native menus.

## Discoveries
- macOS exposes host CPU ticks and VM statistics through existing libc bindings.
- IOAccelerator PerformanceStatistics on this Mac reports Device Utilization %
  (observed via ioreg, Apple M5). Read it directly with IOKit/CF APIs, not a spawned
  shell/ioreg process every frame. Drivers without the key remain unavailable.
- Use physical-memory usage excluding purgeable pages, including wired/compressor
  pages; disk is capacity unavailable to the user on the system filesystem, not I/O.
- Engram tools unavailable; preference/discoveries persist in this document.

## Accomplished
- Chose one root-owned background sampler shared by all windows, ~1 Hz and a
  bounded 60-sample history. No terminal/GPU work in the sampler, no async runtime.
- Footer draws theme-based small meters/sparklines and local computer time; no
  unnecessary preference framework or unrelated UI changes.

## Next Steps
- Implement isolated native collection, background lifecycle, footer, tests and docs.

## Relevant Files
- crates/platform/src/metrics/ — macOS counters and portable sampling/history data.
- crates/ui/src/footer.rs — thin themed meter/sparkline painting.
- crates/app/src/main.rs — one sampler shared across viewports and local clock.

## Footer metric compatibility discovery
- Live native sampling initially returned RAM unavailable even though CPU/GPU/disk
  worked. Current libc's vm_statistics64 has 104 words while this Mac kernel
  returns a valid 40-word prefix. Requiring exact structure size incorrectly
  rejected a supported response. Now accept only replies covering all consumed
  fields through internal_page_count; reject genuinely short/failed replies.
- Added a regression for the versioned VM prefix. Live test then passed with real
  CPU, GPU, 32 GiB physical memory and system-volume capacity values. No zero-filled
  RAM estimate or synthetic GPU percentage was substituted.

## Final Validation — Thin system metrics footer

## Goal
Add a colorful btop-inspired footer with real system metrics and local time.

## Instructions
- Keep the strip thin and read-only; include actual meters/history, not fake data.
- GPU availability is driver-dependent. Disk is capacity, not I/O throughput.

## Discoveries
- IOAccelerator Device Utilization % is exposed on this Mac and reads without sudo.
  Its registry/CF values need dynamic type/range validation and owned-handle cleanup.
- Current libc VM structure includes 104 words; the kernel returns a supported
  40-word prefix. Check all consumed fields, not exact newest structure length.
- CPU requires consecutive tick samples and wrapping-safe deltas; no initial fake 0%.
- Existing parallel config-test directory names used wall time alone. Rare same-tick
  collisions caused a migration test to read another test's default config. Added
  a per-process atomic suffix to the test helper only; five repeated config-suite
  runs and the complete workspace suite then passed. No production config change.
- Local wall time is independent of monotonic sample-age checks. Empty applications
  still require a one-second repaint deadline to keep their clock current.
- Engram tools unavailable; preference, discoveries and final summary persisted here.

## Accomplished
- Added a 24px full-window bottom strip with themed colored caps, usage bars and
  real-history sparklines (up to 60 samples). Clock uses the computer's local time.
- Added root-owned background sampling shared by native windows, ~1 Hz, bounded
  memory and explicit worker/native-handle cleanup. No external metric commands,
  btop dependency, sudo, async runtime or terminal process restarts.
- Native macOS counters report normalized CPU, optional busiest GPU utilization,
  physical RAM and system-volume unavailable capacity. Hover tooltips show GiB and
  metric definitions. Missing/stale counters display —; genuine zero remains 0%.
- Footer uses existing theme palette and remains opaque/readable with transparent
  terminals. Existing resize path adjusts PTY dimensions for the reserved height.
  Toast offset was raised just enough to avoid overlapping the new strip.
- Reused existing locked CoreFoundation and chrono versions as direct dependencies;
  all macOS-specific FFI stays in platform, not UI/workspace/terminal crates.
- 84 workspace tests passed; 5 opt-in tests ignored by default. Added CPU/wrap,
  versioned VM prefix, GPU type/range, bounded history, stale/zero, worker shutdown,
  graph/strip/minimum-width, local clock and live shell preservation regressions.
- Explicit live macOS test passed with real CPU, GPU, RAM and disk values. Explicit
  native AppKit menu test passed. Formatting/check/strict all-target Clippy/release
  build/diff checks passed. Earlier reported validation errors were fixed/retested.
- Final release launched using isolated /private/tmp config/state, /bin/sh and
  opacity 0.85, remained running until stopped. macOS XPC warnings occurred; no
  native screenshot/manual visual acceptance is claimed.

## Next Steps
- Restart cargo run --release and inspect footer colors/graphs/clock on desktop.
- Follow docs/VALIDATION.md at minimum width, across themes/extra windows and with
  actual CPU/GPU workloads. Native collectors currently support macOS only; other
  platforms show unavailable counters plus local time until their collector exists.

## Relevant Files
- crates/platform/src/metrics/{mod,macos}.rs — sampler, native counters and tests.
- crates/platform/{src/lib.rs,Cargo.toml} — exported metrics and existing CF binding.
- crates/ui/src/footer.rs — themed thin footer, meters/sparklines/tooltips/tests.
- crates/ui/{src/lib.rs,Cargo.toml} — exported footer and toast clearance.
- crates/app/{src/main.rs,Cargo.toml} — shared worker/history, chrono clock, lifecycle.
- crates/app/src/tests.rs — actual footer layout/clock/shell regressions.
- crates/config/src/lib.rs — test-only unique temporary-directory suffix.
- Cargo.lock — direct existing dependency references, no new external versions.
- docs/STATUS_BAR.md, README.md, docs/{ARCHITECTURE,PANE_TABS,VALIDATION}.md — behavior/limits/tests.

---
## Goal
Make the footer responsive, allocate exactly 50% to metrics and 50% to host/date info.

## Instructions
- User wants country/public/local IP/date from the computer, without external dependencies.
- Small/half-screen windows must keep metrics understandable, not overlap/cut them off.

## Discoveries
- Existing metric values have a fixed x-offset and width cutoff; they are clipped at
  small widths. Allocate dynamic text widths and omit sparklines before losing labels.
- Configured OS region is not physical location. Public NAT/VPN egress IP cannot
  reliably be inferred from local hardware/network interfaces. Do not invent values.
- Asked asynchronously whether OS region is acceptable and whether external IP lookup
  is allowed. Pending reply: honor the stated no-external-query constraint, explicitly
  label OS region and show unavailable public IP with a truthful tooltip.
- Engram tools unavailable; preferences/decisions persisted in this document.

## Accomplished
- Plan: exact center split, compact meters, adaptive metadata/date text with ellipsis
  and full tooltips; collect native region/interface info in the existing worker.
- No new third-party packages or external geolocation/IP calls. Existing native CF,
  SystemConfiguration and getifaddrs APIs are sufficient for OS-region and local IP.

## Next Steps
- Implement data collection, responsive painting, tests, docs and native/release checks.

## Relevant Files
- crates/platform/src/metrics — native host/network snapshot beside real counters.
- crates/ui/src/footer.rs — exact halves and responsive rendering.
- crates/app/src/main.rs — coherent local date/time formatting.

### Compaction recovery
Recovered the responsive-footer plan: existing implementation is intact; pending work
is exact 50/50 layout, compact metrics and native region/local-network metadata.
Public egress IP is unavailable without external discovery; do not fake geolocation.
Engram tools remain unavailable, so this session summary is persisted here.

---
## Goal
Make the footer readable at half-screen width and split it equally between metrics
and computer/network/date information.

## Instructions
- Exactly 50% left metrics / 50% right information; no new dependencies or external
  network calls. Region is configuration, not physical geolocation; asked for
  clarification asynchronously, no reply during implementation.

## Discoveries
- Fixed value offsets and hiding cells below 70px caused small-window metric loss.
  Values now align dynamically; sparklines disappear before labels/percentages.
- Native CFLocale country code works on older macOS than NSLocale.regionCode.
- SystemConfiguration primary interface plus getifaddrs gives local addresses
  without probes. Loopback/link-local/multicast are not useful LAN candidates.
- Public NAT/VPN egress IP cannot reliably come from local hardware; PUB stays —.
- Engram tools unavailable; implementation decisions/preferences persisted here.

## Accomplished
- Exact center split before padding, thin meters retained in compact mode, dynamic
  metadata labels/date formatting and true ellipsis/full hover info for long IPv6.
- OS region/local IP/interface read in existing background sampler every ~5 seconds.
- Date/time generated from one chrono local timestamp and repainted each second.
- Workspace: 88 tests passed, 6 opt-in ignored. Both live native host/counter checks
  passed separately; fmt, workspace check, strict all-target Clippy and release pass.
- Fixed first-run test's incidental egui border-count assumption; full rerun passed.
- Release smoke process launched using isolated config/data and /bin/sh. It stayed
  running until Ctrl+C; macOS XPC warnings persist. No visual/manual acceptance.
  Initial smoke command used nonexistent kiterm binary; corrected to kiterm-app.
- Refreshed code graph (928 nodes / 3303 edges); no new packages or telemetry.

## Next Steps
- User should visually inspect full/half-screen footer, hover metadata and reconnect
  network; compare configured region to OS settings. Launch: cargo run --release.
- Physical country/public-IP discovery remain unsupported under no external calls.
  Await user preference before adding a network-based source.

## Relevant Files
- crates/platform/src/metrics/{mod,macos,host}.rs — host snapshot/native collection.
- crates/ui/src/footer.rs — equal halves, responsive painting and geometry tests.
- crates/app/src/{main,tests}.rs — coherent date/time and regression assertions.
- README.md, docs/{STATUS_BAR,VALIDATION,SESSION}.md — behavior, limits, checks.

---
## Goal
Move the footer region to the far right beside date/time, without REG/R labels.

## Instructions
- User requires the final group to read ES · DATE · TIME.

## Discoveries
- egui rounds galley widths; ceil fixed field reservations and floor wrap widths
  prevent fractional-pixel clipping with the new grouped text.

## Accomplished
- Combined region/date/time in the last right-aligned field; removed standalone
  region label, preserved public/local IP ordering and compact display.
- Updated UI geometry/text tests and app clock assertions. Focused tests passed.
- Engram tools unavailable; decisions/preferences recorded in this file.

## Next Steps
- Inspect the footer locally with cargo run --release.

## Relevant Files
- crates/ui/src/footer.rs — final region/date/time group and layout tests.
- crates/app/src/tests.rs — updated clock assertions.
- docs/STATUS_BAR.md — corrected display description.

Validation: full workspace tests passed; strict Clippy and release build passed. No manual visual check claimed.

---
## Goal
Remove unavailable public IP from footer and widen metric sparklines.

## Instructions
- User prefers no public-IP field when unavailable; wants percentages closer to
  the left labels so charts can use more space. Keep existing halves/compact mode.

## Discoveries
- Public IP has no collector, only an unavailable label; removing its UI field
  requires no change to native sampling or network behavior.
- Chart width was fixed at 42px; now it occupies the space after label/value,
  reserving enough room for 100% so changing readings do not move the graph.

## Accomplished
- Removed public-IP label/tooltip, kept LAN and right-aligned region/date/time.
- Left-aligned percentages next to metric labels and expanded charts responsively.
- UI suite: eight tests passed, including expanded-chart geometry at 1200/1920px
  and existing narrow-window/IPv6/50%-split tests.
- Engram tools unavailable; preferences and decisions captured here instead.

## Next Steps
- Complete workspace tests, strict Clippy and release checks; visual review local.

## Relevant Files
- crates/ui/src/footer.rs — field removal, dynamic chart geometry and regression tests.

### Final validation
Workspace suite: 89 passed, 6 opt-in ignored; workspace check, strict all-target
Clippy, fmt, diff checks and release build passed. Desktop visual acceptance was
not performed. README/status-bar documentation updated. Remaining step is local
visual review with cargo run --release; implementation/checks are complete.

---
## Goal
Discuss optional computer information for the footer's right half; no implementation requested.

## Discoveries
- Native power-source APIs expose battery/power supply information; ProcessInfo
  provides thermal state (not universal temperature readings) and uptime.
- Native network path/interface APIs expose local connection properties, not
  proof of Internet availability. Hardware/data availability varies by platform.

## Accomplished
- Researched official Apple documentation for locally readable optional fields.
- Proposed optional battery, network/activity, thermal-state and uptime fields,
  keeping the narrow footer uncluttered. No application source changes.
- Engram memory tools unavailable; session context persisted here.

## Next Steps
- Await user's choice before adding any footer fields/settings.

## Relevant Files
- None changed in application code.

---
## Goal
Add battery/power, interface traffic rates and connection type to the footer on
macOS and Linux, without external services or new packages.

## Instructions
- Preserve the exact footer halves, compact layout and region/date/time end group.
- Hide battery on machines without one. Do not fake unknown counters as zero.

## Discoveries
- macOS IFMIB_IFDATA returns 64-bit byte counters; getifaddrs byte counters are
  narrower and can wrap quickly, so use sysctl's native ifmibdata instead.
- SCNetworkInterface type identifies Wi-Fi/Ethernet; en0 alone is ambiguous.
- Linux exposes battery state/online through power_supply sysfs and 64-bit traffic
  through net sysfs. Select default-route interface; avoid summing VPN+physical
  traffic. Peripheral scope=Device batteries must not masquerade as laptop power.

## Accomplished
- Added portable battery/connection/rate snapshot fields and native readers.
- Rates use actual elapsed monotonic time and rebaseline on reset/interface switch,
  missing samples or long gaps. Existing shared background worker remains owner.
- Expanded footer with compact labels, prioritized date/time and full tooltips.
- Linux reader fixtures run on macOS; actual Linux execution is not yet verified.
- Engram tools unavailable; decisions/preferences recorded here instead.

## Next Steps
- Finish automated/native checks, release build, docs and report platform limits.

## Relevant Files
- crates/platform/src/metrics/{mod,host,macos,linux}.rs — portable/native data.
- crates/platform/Cargo.toml — reuse libc on Linux as well as macOS.
- crates/ui/src/footer.rs — status rendering and regression tests.

### Native traffic compatibility fix
The first live check showed IFMIB_IFDATA fails with EPERM on this macOS. Replaced
it with NET_RT_IFLIST2 routing snapshots (64-bit counters, checked message lengths,
unaligned reads). A real subsequent sample reported valid receive/send rates.
Battery read 80%, AC connected/not charging; connection classified as Wi-Fi.
Added malformed/64-bit routing-message regression tests. Engram tools unavailable.

### Final verification and handoff
## Goal
Deliver battery/power, interface traffic and connection type in the right footer.

## Instructions
Keep native macOS/Linux adapters, no new packages or external calls, compact mode.

## Discoveries
- IFMIB_IFDATA is permission-denied here; NET_RT_IFLIST2 works without elevation.
- Battery at 80% on AC may legitimately be not charging; supply != charging state.
- The Linux ABI fixture tests run on macOS, not on real Linux hardware.

## Accomplished
- Completed native macOS and Linux readers, UI status, fallback/ellipsis/tooltips.
- 98 workspace tests passed, 6 opt-in ignored; both native macOS checks explicitly
  passed with actual power/network data. fmt/check/strict Clippy/release/diff pass.
- Resolved initial Clippy errors (owned CFString comparison and test-module order).
- Isolated release smoke stayed alive, stopped Ctrl+C; XPC warnings, no visual claim.
- Updated README/STATUS_BAR/VALIDATION; refreshed graph (981 nodes / 3532 edges).
- Engram tools unavailable; complete session history persisted in this document.

## Next Steps
- Local visual acceptance: charger changes, transfers, interface switching,
  half-screen compactness, tooltips; run cargo run --release.
- Linux cross-build/runtime validation needs cached dependencies + installed target
  or a Linux host. Offline check currently stops at uncached fontconfig-parser.
- CPU/GPU/RAM/disk collectors remain macOS-only; this task added Linux power/network,
  not unrelated system-counter implementations.

## Relevant Files
- crates/platform/src/metrics/{mod,host,macos,linux}.rs — snapshot/native collection/tests.
- crates/platform/Cargo.toml — existing libc made shared for Linux use.
- crates/ui/src/footer.rs — compact/full power/network status and geometry tests.
- README.md, docs/{STATUS_BAR,VALIDATION,SESSION}.md — documentation/validation.

---
## Goal
Add a battery-level progress line matching the footer's left-side metrics.

## Instructions
- Keep the existing footer content/layout; the line must also work in compact mode.

## Discoveries
- Battery starts the existing status text; measuring its full/compact prefix keeps
  the progress line under battery only, without extending beneath network fields.

## Accomplished
- Added a 2px themed green progress line and faint track at the same height as
  metric tracks. Fill uses the real battery percentage; invalid/missing percent
  shows only track, and absent/stale battery has no line.
- UI suite: 11 tests pass, including full/compact 0%, 76%, 100%, missing and NaN.
- Shared Rust/egui rendering works with both existing macOS/Linux data adapters.
- Engram tools unavailable; decision/session persisted locally.

## Next Steps
- Complete workspace checks/release; user can visually verify locally.

## Relevant Files
- crates/ui/src/footer.rs — battery track and regression test.

### Final validation
99 workspace tests passed, 6 opt-in ignored; workspace check, strict all-target
Clippy, formatting, diff checks and release build passed. README test count and
STATUS_BAR progress-line behavior updated. No native visual acceptance claimed;
remaining step is local inspection with cargo run --release.

---
## Goal
Separate the right-side footer elements with middle dots.

## Instructions
- User wants more separation using ·; preserve existing content and compact mode.

## Discoveries
- Battery-prefix measurement remains valid when status elements are joined with
  dots; the progress line still spans only the battery text.

## Accomplished
- Added spaced middle dots between battery, connection and traffic, plus dots in
  wider gaps before local IP and region/date/time. Existing date separators stay.
- Updated compact/full string and separator-count regression assertions.
- Engram tools unavailable; preference/session recorded in this file.

## Next Steps
- Complete checks and rebuild release, then local visual inspection if desired.

## Relevant Files
- crates/ui/src/footer.rs — separators, spacing and existing test updates.

### Final validation
Full workspace tests, strict all-target Clippy, release build, formatting and diff
checks passed. No native visual acceptance claimed. Application source change is
limited to footer.rs; launch locally with cargo run --release.

---
## Goal
Add a sober terminal icon before the path of each pane-local terminal tab.

## Instructions
- User prefers a restrained, fast terminal with no decorative extra controls.
- Reference screenshot shows four tabs in one pane, each with a small terminal
  icon followed by its path. Preserve existing paths, switching and controls.

## Discoveries
- egui 0.32.3 Button accepts a custom-sized Atom and exposes its actual rectangle;
  this reserves icon space while retaining the existing path text/click behavior.

## Accomplished
- Added a small vector terminal glyph (box, chevron and underscore) inside each
  existing tab button, before its path. Uses active/muted theme colors and scales
  with configured header font size; no emoji, font dependency, bitmap or package.
- Added a four-tab geometry/text/color test at two font sizes. No pane focus
  border, new buttons, shell/session changes or application architecture changes.
- Engram tools unavailable; user style preference and decision persisted here.

## Next Steps
- Complete workspace checks/release; user to inspect actual native appearance.

## Relevant Files
- crates/ui/src/lib.rs — pane-header tab icon and regression test.

### Final validation
100 workspace tests passed, 6 opt-in ignored. Workspace check, strict all-target
Clippy and release build passed. Existing real-PTY path-tab click/close and pane
header controls/focus tests still pass. README count updated. Native appearance
has not been manually inspected; next step is cargo run --release locally.

---
## Goal
Replace the filled tab terminal icon with a more minimal glyph and fix padding.

## Instructions
- User wants a more sober/minimal icon and clear spacing from the header edge.

## Discoveries
- Frame-less buttons have no built-in padding. The custom icon atom must reserve
  its own left inset; a minimum header-height button centers icon/text vertically.

## Accomplished
- Replaced the filled box with thin monochrome >_ strokes, no background/frame.
- Reserved 8px before the icon and 6px after it; retained path labels and controls.
- Updated four-tab tests for thin strokes, no filled icon box, edge padding,
  vertical centering and theme colors at two header-font sizes.
- Fixed a test compile mismatch: epaint path stroke colors use ColorMode::Solid.
- Engram tools unavailable; preference/decision recorded here.

## Next Steps
- Complete workspace tests, Clippy and release; native visual review remains local.

## Relevant Files
- crates/ui/src/lib.rs — minimal tab glyph, padding, centering and regression test.

### Final validation
Full workspace tests, strict all-target Clippy, workspace check, release build,
formatting and diff checks passed. Native appearance not manually inspected.
No application source changed outside crates/ui/src/lib.rs. Next step: local
visual inspection using cargo run --release.

---
## Goal
Replace header +/× controls with hover-only terminal/split actions and change pane
focus styling from a filled header to a top border. Clarify requested delimitation.

## Instructions
- User wants three hover icons: new terminal in this pane, split right, split down.
- Remove visible + and × controls, including tab-close ×; shortcuts remain.
- Active pane should use a top line based on foreground color, not a different
  entire-header background. Asked asynchronously whether the requested boundary
  is around each path tab or the entire pane; no reply yet.

## Discoveries
- Hover split commands must carry the clicked pane ID and focus it before central
  dispatch; using only the active pane would split the wrong terminal.
- Keep the action strip's width reserved when hidden to avoid hover layout jumps.

## Accomplished
- Added native vector hover icons and pane-targeted action routing through existing
  central actions. Existing PTYs/split behavior reused; no new dependencies.
- Removed +/× controls; Cmd+W, Ctrl+D and pane context menu still manage closing.
- Unified normal header backgrounds; active top foreground line, flash accent line.
- Updated legacy control/close tests and added real-PTY mouse split coverage.
- Fixed a test-only borrow conflict by computing click coordinates before borrowing.
- Engram tools unavailable; decisions/clarification context recorded locally.

## Next Steps
- Complete checks; await clarification about tab vs whole-pane border before
  implementing that ambiguous part. Do not claim requested boundary is complete.

## Relevant Files
- crates/ui/src/lib.rs — hover controls/removal of old buttons.
- crates/app/src/main.rs — pane-targeted dispatch and focus/flash top line.
- crates/app/src/tests.rs — mouse action, input/session and focus-style regression tests.

### Final validation / pending clarification
101 workspace tests passed, 6 opt-in ignored. Workspace check, strict all-target
Clippy, release, formatting and diff checks passed. Initial legacy assertions
mistook the unchanged sidebar + for removed header controls; scoped them to pane
headers and reran successfully. No native manual visual acceptance claimed.
README count and PANE_TABS documentation updated.

Implemented hover actions/removal of old header buttons and active top-line style.
The extra requested delimiting border is deliberately NOT implemented yet: awaiting
user clarification (each icon/path tab vs entire panel). Do not claim all aspects
of this UI request are finished. Launch current changes with cargo run --release.

---
## Goal
Unify header tab icons with the hover new-terminal icon and delimit each terminal
within a pane's header.

## Instructions
- User clarified the pending border request: distinguish the separate terminals
  sharing one pane's header. Border each icon/path tab, not the full terminal body.
- Use the same terminal icon as the hover action; keep everything else unchanged.

## Discoveries
- A frame-less tab has no trailing padding; reserving 8px after the label prevents
  its new border from touching the path text. Existing left padding is retained.
- Icon counters in hover tests must be scoped to the action strip now that tabs
  intentionally use the same outlined terminal-box glyph.

## Accomplished
- Changed tab icons to the hover action's outlined box + chevron/underscore geometry.
- Added thin theme-divider borders around individual tabs, with spacing and inner
  padding; width follows icon/path content rather than occupying the header row.
- Updated four-tab tests for distinct boundaries, no overlap, icon/text padding,
  matching glyph geometry and transparent icon fills at two font sizes.
- UI and app suites passed. A test initially referenced an unavailable Color32
  helper; replaced with explicit TRANSPARENT comparison and reran successfully.
- Engram tools unavailable; clarified preference/decision persisted here.

## Next Steps
- Complete workspace validation/release; inspect native appearance locally.
- Previous pending border clarification is resolved and implemented.

## Relevant Files
- crates/ui/src/lib.rs — bounded tab headers and matching icons, regression tests.
- crates/app/src/tests.rs — scope hover-icon assertions to the actual action strip.

### Final validation
101 workspace tests passed, 6 opt-in ignored. Workspace check, strict all-target
Clippy, release, formatting and diff checks passed. Native visual acceptance is
not claimed; user can inspect with cargo run --release. PANE_TABS documentation
updated. No remaining implementation work for the clarified tab-border request.

---
## Goal
Cap path-tab widths with ellipsis and restrict the focus line to the selected tab.

## Instructions
- Keep complete paths in existing tooltips; avoid very wide terminal headers.
- Highlight only the selected icon/path tab, not the entire pane/header row.

## Discoveries
- egui AtomExt::atom_max_width applies native single-row ellipsis without changing
  stored path data. The actual internal gap is icon_spacing, not item_spacing;
  subtract both atom gaps and existing padding to enforce the whole-tab 240px cap.
- The UI has the selected button rectangle; pass an optional focus/flash color
  through PaneHeaderStyle rather than reproducing tab geometry in the app.

## Accomplished
- Added a 240 logical-pixel maximum per tab, shrinking further for narrower panes;
  full paths and tooltip behavior retained, no new configuration/dependency.
- Moved the foreground/accent selection line from the app's full-width header to
  the selected tab only. Inactive panes receive no selection line; flash retained.
- Added long Unicode path tests at two widths/fonts and switching active tabs.
- Corrected initial test failure caused by using the wrong egui atom-gap spacing.
- Engram tools unavailable; preference/decision recorded here.

## Next Steps
- Complete all tests, Clippy and release; local visual review remains needed.

## Relevant Files
- crates/ui/src/lib.rs — text width cap, tab-local selection line/style and tests.
- crates/app/src/main.rs — pass selection color, remove full-row selection line.
- crates/app/src/tests.rs — tab-local focus-line regression assertions.

### Final validation
102 workspace tests passed, 6 opt-in ignored. Workspace check, strict all-target
Clippy, release build, formatting and diff checks passed. README count and pane-tab
documentation updated. Long-path tests validate Unicode ellipsis, bounded widths,
unchanged underlying paths and tab-local selection while switching at two fonts
and window widths. Existing independent-PTY hover/split/close tests still pass.
No native visual/manual acceptance claimed; launch locally with cargo run --release.

---
## Goal
Suggest short, task-based git commits for the current uncommitted changes.

## Instructions
- User requested git add/git commit commands, not actual staging or committing.

## Discoveries
- Current changes span zsh/fonts, graphical/native settings, metrics footer and
  pane-header styling, with multiple tasks interleaved in the same tracked files.
- Whole-file staging of shared Rust files would sweep unrelated features into
  the first commit; genuine feature separation requires interactive hunk staging.

## Accomplished
- Inspected git status, diff summary, dependency changes and recent commit style.
- Prepared task-based command groups with git add -p for shared files and explicit
  additions for new assets/modules/docs. No git add or git commit executed.
- Engram tools unavailable; preference for short task-based commits recorded here.

## Next Steps
- User stages appropriate hunks (s/e when combined), reviews cached diffs and
  commits groups in order. Only final tree was tested, not intermediate indexes.

## Relevant Files
- Shared: crates/app/src/{main,tests}.rs, crates/ui/src/lib.rs,
  crates/config/src/lib.rs, crates/platform/src/lib.rs, crates/renderer/src/lib.rs.
- New assets/modules and documentation listed by git status.

---
## Goal
Polish Settings and the workspace sidebar into a restrained, professional native UI.

## Instructions
- User prefers clean/sober styling; remove redundant WORKSPACES title.
- Improve settings typography, inputs, alignment and visual hierarchy without
  changing configuration semantics or adding dependencies/features.

## Discoveries
- An unconstrained horizontal layout's vertical separator consumed all remaining
  dialog height, clipping footer buttons. Constrain the navigation/content body
  explicitly before placing the persistent action row.
- Scoped Settings typography keeps terminal/sidebar font sizing and sessions
  unchanged. Inputs/buttons use consistent height and small corner radii.

## Accomplished
- Sidebar now has full-width padded workspace rows, subtle hover/active backgrounds,
  active accent marker, single-line name ellipsis/full tooltip and no WORKSPACES label.
- Settings now has vertical category navigation, aligned form grids, consistent
  controls/text hierarchy, scrolling preview/content and persistent footer actions.
- Existing 34 app tests pass after fixing the body-height issue; no shell/config
  behavior changes. Engram tools unavailable; style preference/decisions saved here.

## Next Steps
- Add compact-screen/style regression checks, run full suite/Clippy/release and
  native smoke; do not claim manual visual acceptance without actually doing it.

## Relevant Files
- crates/app/src/settings.rs — styling/layout of existing settings controls.
- crates/ui/src/lib.rs — workspace sidebar presentation only.

### Final validation and handoff
## Goal
Deliver the requested professional styling for Settings and the workspace sidebar.

## Instructions
Clean/sober presentation, no redundant WORKSPACES title, preserve all behavior.

## Discoveries
- Keep dialog styling scoped; terminal preview and configured sidebar/header sizes
  continue to use their existing fonts. Body control type is normalized to 14px,
  headings 20px, notes 12px; the configured proportional UI font family is retained.
- Full-row sidebar custom painting retains labeled/selected accessibility metadata.

## Accomplished
- Aligned form grids, consistent input/dropdown/button heights, restrained corners,
  semantic error/warning colors, vertical categories and persistent right-aligned
  primary action. Preview is inside scrolling content with quieter checkerboard.
- Sidebar has no title/circle glyphs, padded full-width rows, subtle active/hover
  styling, accent marker and long-name ellipsis/full detail tooltips.
- 104 workspace tests passed, 6 opt-in ignored; check/fmt/strict Clippy/release/diff
  passed. Added compact viewport/category/footer and sidebar-selection tests.
- Native isolated smoke stayed running; stopped Ctrl+C. Existing XPC warnings;
  no visual/manual acceptance or Linux execution claimed.
- README/SETTINGS/VALIDATION updated. Engram tools unavailable; session saved here.

## Next Steps
- User should inspect actual appearance via cargo run --release, Cmd+, and try
  sidebar resizing/hover/context menus. No required implementation remains.

## Relevant Files
- crates/app/src/settings.rs — local styling, category navigation/forms/footer.
- crates/ui/src/lib.rs — workspace sidebar rows and UI regression test.
- crates/app/src/tests.rs — compact/large dialog geometry and session regressions.
- README.md, docs/{SETTINGS,VALIDATION,SESSION}.md — documentation/validation.

---
## Goal
Reduce oversized dialog text, style workspace rename and disable Settings collapse.

## Instructions
- User does not want the Settings collapse arrow or collapse functionality.
- Workspace rename must match the restrained styled forms; reduce large text.

## Discoveries
- egui paints a Window title before its content closure, so styling only the body
  leaves the title inherited from the app's potentially large Heading size.
- collapsible(false) removes arrow/double-click toggling but does not reopen an
  already saved collapsed state. Reset that specific Settings collapse state open.

## Accomplished
- Explicit 16px Settings/workspace dialog titles and section headings; Settings
  body/buttons 13px, supporting notes 11px. Terminal preview font is unchanged.
- Settings is non-collapsible, including cached-state recovery.
- Workspace dialog gets matching padding, restrained corners, 30px name input,
  compact typography and right-aligned primary action; autofocus/Enter/Escape kept.
- Added typography/collapse-recovery/double-click and rename/Enter/Escape/session tests.
- Engram tools unavailable; preferences and discoveries recorded here.

## Next Steps
- Complete tests, Clippy/release and update documentation with actual results.

## Relevant Files
- crates/app/src/settings.rs — compact title/type and non-collapsible Window.
- crates/app/src/main.rs — workspace dialog styling only.
- crates/app/src/tests.rs — typography, collapse and rename behavior regressions.

### Final validation
106 workspace tests passed, 6 opt-in ignored. Workspace check, strict all-target
Clippy, release build, formatting and diff checks passed. New tests verify compact
16px titles/13px controls even with a 28px global UI preference, recovery from
stored collapsed Settings state, no double-click collapse, rename Enter/Escape
behavior and preserving live shell PID. Updated README count and SETTINGS docs.
No native visual acceptance claimed; restart using cargo run --release.

---
## Goal
Fix oversized workspace rename dialog and let Escape cancel every modal.

## Instructions
- Preserve regular padding; rename should fit its content, not expand empty space.
- Escape closes all modal types without committing edits or reaching the shell.

## Discoveries
- The rename action row used a right-to-left layout directly in a vertical parent,
  so its vertical centering consumed available height. A horizontal row bounds it
  to control height; existing 16px padding and 30px controls need not change.
- Escape must be consumed before focused inputs/popups and before dialog drawing,
  with topmost priority (workspace confirmation, Settings, workspace editor).

## Accomplished
- Bounded the workspace action row; rename is content-sized with existing padding.
- Central modal Escape handling cancels the topmost dialog. Settings restores saved
  preview fonts; no config write, workspace deletion or PTY termination occurs.
- Modal Escape bypasses global shortcut capture; ordinary terminal Escape remains
  routed normally when no modal is open.
- Added geometry tests at two UI sizes, every-modal cancel tests, layered-modal
  priority and normal/modal Escape routing assertions.
- Engram tools unavailable; bugfix/decisions recorded locally.

## Next Steps
- Complete workspace tests/Clippy/release, update documentation, local visual review.

## Relevant Files
- crates/app/src/main.rs — bounded rename action row and central Escape routing.
- crates/app/src/tests.rs — size/cancellation/session/input regressions.

### Final validation
108 workspace tests passed, 6 opt-in ignored. Workspace check, strict all-target
Clippy, release build, fmt and diff checks passed. Rename geometry is bounded
under 240px high/440px wide at normal/large global UI sizes; existing paddings kept.
Tests cancel new/rename/description/Settings/close-confirmation with one Escape,
verify drafts discarded and live PID unchanged, topmost-only closure, and normal
terminal Escape routing. README count and SETTINGS docs updated. No native visual
acceptance claimed; next step is local inspection via cargo run --release.

---
## Goal
Add icons to the Settings sidebar categories.

## Instructions
- Small visual-only change; use the established sober/minimal style.

## Discoveries
- Fixed-size icon/text atoms keep category labels aligned across selected and
  frame-less navigation buttons, without increasing the existing 132px column.

## Accomplished
- Added 14px native vector icons: sun, text T, panel, sliders, keyboard and code
  chevrons for the six categories. Thin monochrome strokes follow active/muted
  theme text colors. No emoji, external package or special-font dependency.
- Kept category names/actions and dimensions; full labels remain in hover tooltips.
- Extended compact/light/dark navigation tests to verify icon presence/alignment.
- Engram tools unavailable; style decision/session persisted locally.

## Next Steps
- Complete workspace checks, Clippy and release; local visual inspection.

## Relevant Files
- crates/app/src/settings.rs — category icon painting/layout only.
- crates/app/src/tests.rs — navigation icon/alignment assertions.

### Final validation
108 workspace tests passed, 6 opt-in ignored; strict all-target Clippy, release,
formatting and diff checks passed. Existing category/compact viewport test now
also verifies each icon and consistent label alignment across light/dark themes.
The first alignment assertion exposed selected/nonselected frame-padding differences;
kept equal padding via frame(true) + frame_when_inactive(selected), retaining only
selected/hover backgrounds. Full suite rerun passed. No native visual acceptance
claimed. SETTINGS docs updated; local launch is cargo run --release.

---
## Goal
Make right/down splits inherit the current directory of their parent terminal.

## Instructions
- A split from www/html must launch its new shell in www/html, not workspace root.
- Preserve inactive sessions and support both macOS and Linux where native lookup
  is permitted; keep the smallest correction in existing split/session paths.

## Discoveries
- Workspace::split_focused built Pane::new(self.directory), ignoring the active
  pane's selected terminal directory. App::split also skipped the forced cwd
  refresh already used by NewTab, so recent cd could be missed by 1s polling.
- Linux process_directory was unsupported; /proc/<pid>/cwd supplies the same
  native lookup contract without a dependency or shell subprocess.

## Accomplished
- Split model now inherits its focused tab directory; app forces live refresh
  before cloning/splitting. All shortcut/hover/context actions share this path.
- Added Linux /proc cwd reader, retained unsupported fallback for other targets.
- Added pure model active-tab/other-pane directory cases and real PTY tests for
  right/down via shortcuts and header commands, including unfocused parent hover,
  spaces/Unicode paths, stale throttled metadata, child pwd and independent PIDs.
- Focused native test passed. Fixed a test-command escaping error, not production.
- Engram tools unavailable; bugfix/discovery recorded here.

## Next Steps
- Complete workspace tests, Clippy/release, docs and honest platform report.

## Relevant Files
- crates/workspace/src/lib.rs — inherit selected parent tab directory, unit test.
- crates/app/src/main.rs — forced cwd refresh before splits.
- crates/app/src/tests.rs — real-shell directory inheritance regression cases.
- crates/platform/src/lib.rs — Linux live cwd lookup and own-process test cfg.

### Final validation / handoff
110 workspace tests passed, 6 opt-in ignored. Workspace check, strict all-target
Clippy, release, formatting and diff checks passed. Right/down inheritance was
verified with real macOS /bin/sh PTYs via keyboard and header action paths, stale
metadata, nonfocused parent, Unicode/spaces and actual child pwd/native cwd.
Parent sessions stay alive; workspace root stays unchanged. README/PANE_TABS/
VALIDATION docs updated. Linux reader implemented using std read_link; no Linux
runtime or cross-build success is claimed. No native GUI manual acceptance claimed.
Next step: user restarts with cargo run --release and tests their usual shell cd.

---
## Goal
Color the battery progress line by charge level.

## Instructions
- >50% green; 20–50% inclusive yellow; <20% red. User's 27% must be yellow.

## Accomplished
- Replaced constant green with theme ANSI green/yellow/red threshold selection.
- Kept percentage geometry, missing-value behavior and all other footer elements.
- Expanded the existing compact/full progress test with 19.9, 20, 27, 50 and 50.1
  boundary cases alongside 0/76/100/missing/NaN.
- Engram tools unavailable; threshold preference recorded here.

## Next Steps
- Complete workspace tests, Clippy/release and update progress-line documentation.

## Relevant Files
- crates/ui/src/footer.rs — battery tint selection and existing test cases.

### Final validation
110 workspace tests passed, 6 opt-in ignored. Strict all-target Clippy, release,
formatting and diff checks passed. Explicit 27%, 20% and 50% cases are yellow in
both footer widths; invalid readings retain the unavailable track. STATUS_BAR
threshold documentation updated. No native visual acceptance claimed; restart
with cargo run --release to inspect the updated bar.

---
## Goal
Use the Japanese 気 (U+6C17, ki) as Kiterm's application icon.

## Instructions
- User wants this exact character; preserve the sober monochrome direction.

## Discoveries
- winit's window icon does not set the macOS Dock icon; use native NSApplication
  icon assignment for Cargo launches and CFBundleIconFile/ICNS for the .app.
- Existing objc2/image dependencies support this; enable NSImage/NSData features,
  no new package. Share decoded viewport icon through existing egui context data.
- Native iconutil rejected the valid-size iconset in this environment; assembled
  the standard PNG-backed ICNS container and verified decoding through AppKit.

## Accomplished
- Created SVG source, 1024px PNG, 256px window PNG and multiresolution ICNS showing
  exact 気 on a dark minimal rounded tile; inspected the rendered PNG.
- Wired root/additional native viewport icons and runtime macOS Dock icon.
- Bundle script now installs Resources/Kiterm.icns and CFBundleIconFile.
- PNG/alpha/header unit test passed; opt-in main-thread AppKit check decoded PNG
  and ICNS and set the application icon, while existing menu assertions passed.
- Engram tools unavailable; icon preference/decisions captured here.

## Next Steps
- Complete workspace suite/Clippy/release, build/validate .app and docs.

## Relevant Files
- assets/icon/ — SVG source and distributable icon variants.
- crates/app/src/main.rs — shared native viewport/Dock icon setup.
- crates/platform/src/lib.rs, Cargo.toml — isolated AppKit image assignment.
- scripts/bundle-macos.sh — bundle icon resource/plist.
- crates/app/src/tests.rs, crates/platform/tests/native_menu.rs — validation.

### Final verification / handoff
## Goal
Deliver the 気 application icon for Cargo launches and the macOS bundle.

## Instructions
Use the exact Japanese character, sober monochrome styling, existing Rust stack.

## Discoveries
- Runtime macOS AppKit icon assignment and bundle CFBundleIconFile are separate.
- Iconutil rejected the source iconset; the assembled PNG-backed ICNS decodes in
  native AppKit. No new package/version is added; only existing crate features.

## Accomplished
- Source SVG and 1024/256 PNG + multiresolution ICNS created; visually inspected PNG.
- Root/child viewport icon sharing and macOS Dock assignment implemented.
- Bundle resource/plist integration complete; .app generated and strictly signed.
- 111 workspace tests passed, 6 ignored; check/fmt/strict Clippy/release/diff passed.
- Explicit native test decoded PNG/ICNS and set NSApplication icon; menu passed.
- Standalone release smoke stayed alive, then stopped Ctrl+C (existing XPC warnings).
- Engram tools unavailable; preference/discoveries persisted locally.

## Next Steps
- User restarts via cargo run --release to see the Dock icon.
- Bundle launch is NOT validated: direct process exited 1, LaunchServices open gave
  -10827/kLSNoExecutableErr despite a present executable and valid signature/plist.
  Recheck Finder launch outside this restricted environment. No visual/native
  Finder acceptance or Linux icon display success is claimed.

## Relevant Files
- assets/icon/{kiterm.svg,kiterm.png,window.png,kiterm.icns,README.md} — assets/notes.
- crates/app/src/main.rs — decoded/shared window icon and native Dock initialization.
- crates/platform/{Cargo.toml,src/lib.rs} — existing AppKit image features/function.
- scripts/bundle-macos.sh — Resources/Kiterm.icns and CFBundleIconFile.
- crates/app/src/tests.rs, crates/platform/tests/native_menu.rs — icon validation.
- README.md, docs/{VALIDATION,SESSION}.md — validation/limits.

---
## Goal
Clarify the earlier automated launch error and assess distribution readiness.

## Instructions
- User confirms Finder launch works; considers this the first stable version and
  wants to distribute to more users. Advice requested, not publication/code work.

## Discoveries
- -10827/kLSNoExecutableErr was an automation observation, not a proven app defect;
  user confirms successful normal Finder launch. Corrected active icon notes.
- Current bundle is arm64-only, ad-hoc signed (no TeamIdentifier or hardened runtime).
  No Developer ID/notarization pipeline exists. otool links only system libraries.
- Bundle minimum is declared macOS 12 but old-version/Intel/Linux runtime not tested.
- 111 regular tests passed previously; opt-in interactive/manual coverage remains
  a separate acceptance gate. README still has historical stale distribution text.
- Official Apple guidance: Developer ID + hardened runtime + notarization for a
  normal outside-App-Store release; notarytool/stapler supported. GitHub Releases
  supports downloadable binaries/release notes.

## Accomplished
- Read-only git/bundle/architecture/signature/dependency audit and primary-source
  research. Recommended a controlled macOS arm64 beta before broad stable release.
- Proposed signed/notarized DMG on GitHub Releases, clean-user/download testing,
  licensing notices, versioning/checksums and later release automation.
- Updated factual Finder validation docs only. No release uploaded or signing done.
- Engram tools unavailable; user correction/distribution interest persisted here.

## Next Steps
- If authorized, prepare release tooling/checklist, establish minimum supported
  macOS/hardware, signing credentials and a small external tester cohort.

## Relevant Files
- assets/icon/README.md, docs/VALIDATION.md — corrected Finder observation.
- scripts/bundle-macos.sh — currently local ad-hoc bundle, not production signing.
- target/Kiterm.app — inspected current artifact, no modification.

## AI usage panel — session recovery
Goal: Cmd+J toggles a full-width non-modal AI usage panel above the metrics footer, with local provider/model metrics and a yearly activity heatmap. No implementation changes yet. Inspected Codex JSONL (new token_usage_record and older cumulative token_count), Claude assistant usage, OpenCode legacy JSON and modern SQLite message table, Copilot CLI events. Cursor account quotas are not reliably available locally. Must distinguish recorded token share from subscription quota, avoid double counting caches/reasoning/duplicate responses, and never access credentials or transmit conversations. Plan: background lazy local-only collection, existing platform/UI/app crates, central configurable action and old-default migration; no new third-party crates. Preserve existing uncommitted changes. Pending optional user question about local-only versus official APIs; default local-only. Engram tools unavailable; using this recovery note.

## Goal
Implement the global Cmd+J AI usage panel above the system footer, with actual
local provider/model metrics and a yearly contribution heatmap.

## Instructions
- Non-modal, full application width, independent of panes.
- Detect Codex, Claude Code, OpenCode, GitHub Copilot and Cursor; report trustworthy
  detailed usage, percentages and charts. Preserve existing functionality.
- Optional API/privacy question unanswered; implementation defaults to local-only.
- Preserve explicit customized shortcuts and do not modify user HOME files.

## Discoveries
- Codex uses new per-response token_usage_record as well as old cumulative
  token_count; repeated cumulative snapshots must not be summed.
- Claude assistant message IDs repeat across streaming records; synthetic errors
  have no real usage. Claude/OpenCode cache conventions differ from Codex.
- OpenCode has a current SQLite message ledger as well as migrated legacy JSON.
  Prefer DB, query allowlisted metric columns read-only, never auth tables.
- Copilot SDK usage events can be ephemeral; Cursor has no supported local
  account-usage adapter here. Installation/data evidence is not account quota.
- Local share and historical quota snapshots must be explicitly distinguished.
- User's custom TOML changes sidebar shortcut and lacks new Cmd+J; deliberately
  not overwritten. User needs to add toggle_ai_usage through Settings or TOML.
- Engram tools are unavailable; recording session continuity here.

## Accomplished
- Added platform local collector, bounded cancellable JSONL parsers, file-metadata
  cache, response deduplication and optional system SQLite adapter; no new packages,
  CLI execution, credentials, external requests or persisted conversation copies.
- Lazy request-driven worker shared across windows, refreshing every 60 seconds
  while any panel is visible. No scans during default application startup.
- Added configurable ToggleAiUsage/Cmd+J, exact old saved-default migration and
  regression tests preserving custom bindings and normal/control-J.
- Added resizable full-width bottom panel above existing footer, provider/source
  status, tokens/cache/reasoning/sessions/records, local-share bars, historical
  Codex quotas, model/backend/reported-cost details, daily bars and yearly heatmap.
- Tests: 127 passed, 8 opt-in ignored; both explicit local collector and populated
  headless dashboard tests passed. Real PTY input/session preservation tested.
- Formatting/check/strict Clippy/release/ad-hoc .app verification passed.
- Native non-TTY automation aborted during NSApplication registration; PTY launch
  stayed alive with existing XPC warnings. A subsequent bundle-under-PTY attempt
  exited 1 without diagnostics. No native manual visual success claimed.

## Next Steps
- Add Cmd+J → toggle_ai_usage to user's explicit custom shortcut list.
- Manually inspect the panel, native shortcut, scrolling, resize and secondary
  windows on desktop; Linux runtime validation remains pending.
- If requested later, research authenticated official quota APIs separately;
  do not scrape auth files or manufacture billing percentages.

## Relevant Files
- crates/platform/src/ai_usage/{mod,parsers,sqlite}.rs — local discovery/metrics/worker.
- crates/ui/src/ai_usage.rs — non-modal dashboard and annual contribution heatmap.
- crates/app/src/main.rs, tests.rs — global panel/action/shared monitor, PTY tests.
- crates/keybindings/src/lib.rs, crates/config/src/lib.rs — action/default migration.
- crates/platform/Cargo.toml, crates/ui/Cargo.toml, Cargo.lock — reused existing deps.
- docs/AI_USAGE.md, config.example.toml, README.md — sources/privacy/configuration.
- docs/VALIDATION.md — exact test results and native-automation caveats.
- target/Kiterm.app — rebuilt local ad-hoc bundle; not a signed public release.

## AI dashboard layout — implementation notes
- What: arranged activity/heatmap/daily chart and model table in two equal columns
  at >=1160px available panel width, stacked below that; retained existing data.
- Why: requested responsive organization and simpler provider summaries.
- Where: crates/ui/src/ai_usage.rs.
- Fixed: provider frames inherited the outer horizontal layout, causing labels
  and bars to flow side by side/overlap. Explicit vertical card layout and 190px
  bars now keep name/status above the meter. Removed quota/source detail text
  from the cards as requested; collectors and other metrics are unchanged.
- Tests: four focused AI UI tests pass, including 640/1000/1200/1600px layouts
  and all five provider headers/status/bar non-overlap with long hidden notes.
- Engram mem_save unavailable; persisting findings here.

## Goal
Reorganize the AI dashboard responsively and simplify provider cards.

## Instructions
Keep existing information/data, with heatmap and models side by side when space
allows and vertically stacked in narrow windows. Provider summaries must contain
only name, detection state and progress meter; remove other card text.

## Discoveries
- Card frames inherited the horizontal parent layout, causing text/meter overlap.
- A 54-week heatmap requires 574px at the current minimum cell size; 1160px of
  available content width accommodates two columns with normal spacing.

## Accomplished
- Changed only dashboard UI and its documentation/session notes.
- Activity/heatmap/daily bars occupy the left column; selected-period models occupy
  the right. Both retain their horizontal scrolling. Narrow layouts stack them.
- Explicit vertical, 190px provider cards remove overlapping text; quota/source
  explanations removed from cards, without modifying underlying collection.
- Added deterministic geometry and non-overlap regressions at four window widths.
- Format, workspace check, 129 tests (8 opt-in ignored), strict all-target Clippy,
  release build and local target/Kiterm.app bundle rebuild all passed.
- No shortcuts, provider collection, PTYs, workspaces or configuration changed.

## Next Steps
Inspect the updated panel in the desktop application; native visual inspection
was not performed in this session.

## Relevant Files
- crates/ui/src/ai_usage.rs — responsive sections, compact cards and UI tests.
- docs/AI_USAGE.md — current responsive/card behavior.
- target/Kiterm.app — rebuilt local application.

## Thin AI usage meters — change record
What: set both provider and model progress bars to 12px height, with 9px embedded
value text to avoid clipping, preserving values, colors, widths and layout.
Why: user requested thinner bars because the current meters occupy too much space.
Where: crates/ui/src/ai_usage.rs.
Learned: egui ProgressBar clips its embedded text to the bar rectangle; reducing
height alone cuts off labels. Added a geometry/text-fit regression, passing with
the existing responsive and provider non-overlap tests. Engram tools unavailable.

## Goal
Make all AI dashboard progress bars thinner without changing their information.

## Instructions
Minimal style-only change; preserve existing features and layout.

## Discoveries
Embedded egui progress text is clipped to the bar bounds, so its size must fit.

## Accomplished
Provider and model meters now use 12px height and fitted 9px labels. Added a
non-clipping geometry test. Workspace tests, format/check, strict Clippy and
release/.app rebuild passed. No provider, shortcut or terminal behavior changed.

## Next Steps
Inspect the thinner meters in the desktop application; no manual visual test claimed.

## Relevant Files
- crates/ui/src/ai_usage.rs — thin meters and regression test.
- docs/SESSION.md — change record and validation.
- target/Kiterm.app — rebuilt local app.

## Add Antigravity — implementation record
What: added Antigravity as the sixth supported AI client, including automatic
agy/antigravity executable, known macOS application and macOS/Linux data-directory
checks, plus a theme-based meter color and six-provider UI tests.
Why: user explicitly requested Codex, Claude Code, OpenCode, Copilot, Cursor and
Antigravity in the panel.
Where: crates/platform/src/ai_usage/mod.rs, crates/ui/src/ai_usage.rs,
crates/app/src/tests.rs, docs/AI_USAGE.md.
Learned: official current CLI is agy, normally ~/.local/bin/agy. Local inspection
found ~/.antigravity and ~/.gemini/antigravity data, but no verified CLI/app in
checked installation paths. These are not proof of an active installation.
No compatible local usage reader was identified/implemented: detection only,
no invented tokens, account quotas or heatmap events; no credential/conversation
files or protobuf contents read. Unit fixtures verify no traversal of private
Antigravity data. Existing unrelated git panel edits were preserved.
Engram tools unavailable; recording the decision/discovery here.

## Goal
Add Antigravity to the existing AI dashboard alongside the five existing clients.

## Instructions
Use the existing collector/UI architecture, preserve custom shortcuts, thin bars
and responsive columns, and do not invent usage or access credentials.

## Discoveries
The official CLI is agy, installed by default in ~/.local/bin; the older launcher
is antigravity. The current machine has Antigravity local-data directories, but
those do not prove an active installation. No compatible local usage reader was
identified/implemented; binary conversation/configuration data was not parsed.

## Accomplished
- Added sixth Provider/ALL entry and display name.
- Added CLI/macOS-app and macOS/Linux user-data evidence detection.
- Added theme color; existing filters/cards automatically include all six clients.
- Updated UI and opt-in app tests to derive expected counts from Provider::ALL.
- Added three platform regressions for membership, executable/app discovery without
  execution, and private-data isolation/unavailable metrics.
- Workspace tests: 139 passed, 0 failed, 8 opt-in ignored. Format/check, strict
  all-target Clippy, release and local target/Kiterm.app rebuild passed.
- Preserved unrelated existing git feature edits and all other previous changes.

## Next Steps
Desktop visual inspection remains unperformed. A separate compatible local usage
adapter would be needed to show Antigravity tokens, model history or quotas.

## Relevant Files
- crates/platform/src/ai_usage/mod.rs — sixth provider, detection, source note/tests.
- crates/ui/src/ai_usage.rs — meter color and six-provider UI assertions.
- crates/app/src/tests.rs — dynamic provider count in opt-in live UI test.
- docs/AI_USAGE.md — detection-only support and official CLI reference.
- target/Kiterm.app — rebuilt local app.

## Fix Git line history and date presets — implementation record
What: verified/completed the pending full-window shortstat collection, aligned
rendered aggregation timestamps with Git's committer-date filtering, made daily
commit/line charts use the selected date range, and normalized historical years
to Year. Removed stale "30-day diff window" and cap explanations.
Why: user reported incorrect insertion/deletion totals and rolling presets for
past years. The committed collector only populated line stats for the latest
30 days/400 commits, while commit headers covered historical years.
Where: crates/platform/src/git/mod.rs and crates/ui/src/git_panel.rs.
Learned: Git date filtering and displayed dates must agree; %at is author time
while --since/--until use committer time. The collector now uses %ct/local time.
Line numbers are cumulative per-commit changes, not current repository LOC.
Pre-existing uncommitted fixes (including app refresh behavior) were preserved.
Tests: actual temporary Git repository with additions/deletions at 1/7/30-day
boundaries and historical-year dates, plus differing author/committer dates,
passes. UI tests verify preset totals, mouse year switching -> Year, rolling
presets -> current year, and 1/7/30/365-day chart geometry.
Engram mem_save unavailable; recording the completed bugfix here.

## Goal
Correct Git insertion/deletion history for date presets and historical years,
defaulting to Year whenever another year is selected.

## Instructions
Keep existing UI and repository/session behavior. Preserve pre-existing working
changes in app refresh and the partial Git history fix.

## Discoveries
The old committed implementation populated diffstats only for the latest 30 days
and 400 commits. The daily chart also remained a fixed 30-day view. Author dates
could disagree with Git's committer-date query boundaries.

## Accomplished
- Completed/verified collection of per-commit shortstat throughout the queried
  year/window, retaining the pending 5,000-commit cap and partial-history warning.
- Used committer timestamps consistently for queries, local dates and aggregation.
- Historical years normalize to Year, including restored/programmatic state.
  Arrow year changes set Year; rolling presets return to the current year.
- Daily charts use the exact selected interval in commits or lines-changed mode,
  with positive-width bars even for a complete year. Updated stale captions.
- Added actual Git repository regressions spanning preset boundaries, previous
  years, insertions/deletions and differing author/committer dates.
- Added UI metric, year mouse interaction and daily chart geometry regressions.
- Format/check, 143 tests (8 opt-in ignored), strict Clippy and release/.app rebuild
  passed. No native visual acceptance claimed.

## Next Steps
Inspect the updated Git panel locally, switching presets and years. Very large
queried histories remain capped and explicitly marked partial; totals describe
cumulative committed line changes, not current repository line count.

## Relevant Files
- crates/platform/src/git/mod.rs — aligned dates, complete per-record diffstats/tests.
- crates/ui/src/git_panel.rs — year/preset consistency, period charts and UI tests.
- crates/app/src/main.rs — pre-existing refresh edits preserved, not changed here.
- docs/SESSION.md — findings and validation.
- target/Kiterm.app — rebuilt local application.

Primary reference consulted: https://git-scm.com/docs/git-log (shortstat and %ct).

## Compact draggable workspace sidebar — implementation record
What: compacted workspace labels/rows, registered an actual bold UI font face,
added before/after drag-drop workspace ordering with persistence, and replaced
visible sidebar-header glyph buttons with right-aligned pane-style vector icons.
Why: user requested smaller/bolder names, compact spacing, arbitrary mouse
reordering and consistent minimal header controls.
Where: crates/ui/src/lib.rs, crates/workspace/src/lib.rs, crates/app/src/main.rs,
crates/app/src/tests.rs and crates/platform/src/lib.rs.
Learned: egui font IDs have no weight field, so bold requires resolving a real
font face through existing fontdb. A regular-only custom family falls back to
system bold sans-serif; if none exists, proportional fallback remains usable.
Drag/drop changes only the serialized workspace Vec order, not active IDs/PTYS.
Tests: manager order/invalid/no-op invariants, actual pointer drags in both
directions, outside cancellation, preserved PIDs/active workspace, state reload,
numeric shortcut order, compact/bold label metadata, right-aligned vector icons
and both header actions pass. Engram tools unavailable; recording here.

## Goal
Make the workspace sidebar compact, support drag-to-reorder and align minimal
pane-style header icons to the right.

## Instructions
Use smaller bold workspace names and tighter sidebar spacing. Preserve sessions,
selection, existing shortcuts and persisted workspace structure.

## Discoveries
- egui requires a separately resolved font face for real bold typography.
- Drag/drop must use contains-pointer-aware APIs, not hovered(), while another
  row is dragged. UUID-based commands avoid index changes and session recreation.
- Horizontal header layout needs a bounded horizontal parent to keep row geometry
  stable across frames and preserve ordinary click selection.

## Accomplished
- Default labels now render at 12px (base sidebar size minus 2, minimum 8) in a
  real bold font when available; regular-only custom faces fall back to system
  bold sans-serif. Rows are 24px compact / 28px comfortable at default font size.
- Right-aligned 1px vector controls replace visible-header glyph buttons, matching
  pane-control dimensions/hover treatment and retaining create/collapse actions.
- Added drag insertion marker and before/after reordering, persisted immediately
  without changing active workspace/pane/terminal IDs or PTY processes.
- Added model, native-font, header geometry/click and real PTY pointer-drag tests;
  covered both directions, outside cancellation, persisted restore and Cmd+1 order.
- 147 tests pass, 8 opt-in ignored. Format/check, strict Clippy, release and local
  target/Kiterm.app rebuild passed. No new dependencies or configuration fields.

## Next Steps
Inspect the updated sidebar in the native desktop application; no manual visual
acceptance or Linux runtime execution is claimed.

## Relevant Files
- crates/ui/src/lib.rs — compact labels, vector header controls and drag/drop.
- crates/workspace/src/lib.rs — validated UUID-based reorder operation and tests.
- crates/app/src/main.rs — persistence command and bold font registration.
- crates/app/src/tests.rs — pointer drag, persistence and PTY preservation test.
- crates/platform/src/lib.rs — real bold system font lookup and font-weight test.
- docs/SETTINGS.md — current sidebar typography/order behavior.
- target/Kiterm.app — rebuilt local application.

## Fix customized-shortcut hints — implementation record
What: removed hardcoded shortcut suffixes from sidebar/pane/workspace/AI/Git
tooltips and terminal empty/exited hints. Added one central action_hint formatter
that reads only active bindings, lists alternatives and omits unbound shortcuts.
Why: user remapped ToggleSidebar from Cmd+B to Option+Cmd+b, but hover text still
showed the old fixed shortcut.
Where: crates/keybindings/src/lib.rs, crates/ui/src/{lib,ai_usage,git_panel}.rs,
crates/app/src/main.rs and crates/app/src/tests.rs.
Learned: active preferences must be the same source for the dispatcher and hints;
do not read default lists or parse TOML independently on every hover. Workspace
position/last-workspace hints also need actual configured actions, not Cmd+index.
Tests: custom/alternative/removed binding formatting passes; actual sidebar hover
after writing/reloading a temporary custom TOML shows Option+Cmd+b, updates when
removed without inventing Cmd+B, and keeps the terminal PID unchanged.
Engram tools unavailable; recording completed bugfix here.

## Goal
Make all displayed shortcut hints reflect the user's active custom configuration
rather than hardcoded default combinations.

## Instructions
Preserve customized TOML, existing sidebar changes and keyboard routing. Do not
re-read files independently on hover or reintroduce shortcuts the user removed.

## Discoveries
Sidebar, pane, workspace and AI/Git tooltips contained literal default strings.
Empty-workspace and exited-shell instructions did too. The actual dispatcher
already used the correct active preferences; tooltip text was the faulty layer.

## Accomplished
- Added central action_hint formatting in keybindings, using active bindings only.
- Wired all shortcut tooltips and terminal action instructions to current config.
- Multiple alternatives are shown; unbound actions have no shortcut suffix.
- Workspace hints map actual position/last-workspace actions, including Cmd+9
  alternatives, instead of inventing Cmd+index for unsupported positions.
- Added active/remapped/removed/multiple-binding tests and actual headless sidebar
  hover assertions after temporary TOML reload; running shell PID preserved.
- Format/check, 150 tests (8 opt-in ignored), strict Clippy and release/.app rebuild
  passed. No user HOME configuration modified. Native visual acceptance not claimed.

## Next Steps
Restart the rebuilt application. Later manual TOML edits require configuration
reload or restart, consistently with the keyboard dispatcher.

## Relevant Files
- crates/keybindings/src/lib.rs — active action hint formatter and tests.
- crates/ui/src/lib.rs — sidebar, workspace and pane tooltips.
- crates/ui/src/ai_usage.rs, crates/ui/src/git_panel.rs — active panel shortcuts.
- crates/app/src/main.rs — binding propagation and terminal action instructions.
- crates/app/src/tests.rs — custom TOML reload/hover regression.
- docs/SETTINGS.md — active shortcut hint behavior.
- target/Kiterm.app — rebuilt local app.

## Sidebar header left alignment — implementation record
What: moved existing sidebar header controls to the left, removed only the 8px
top inner margin and sized their hit areas from the configured pane-header height.
Why: user requested left alignment and equal vertical spacing with the pane header.
Where: crates/ui/src/lib.rs; docs/SETTINGS.md.
Learned: the sidebar frame has a 1px stroke; header_height - 2px control hit areas
center its 12x10px icons exactly at header_height/2, including comfortable density
and larger configured header fonts. Side/bottom padding and visual button order
remain unchanged. Geometry/action tests and sidebar drag/custom-tooltip regressions
pass. Engram tools unavailable; recording the completed change here.

## Goal
Move sidebar header icons to the left and align them vertically with pane headers.

## Instructions
Reduce upper padding; preserve other spacing, vector style, actions and custom
shortcut tooltips.

## Discoveries
Sidebar frame stroke contributes 1px to the content origin. Removing the top
margin and using pane header height minus both frame strokes centers controls
correctly across density/font settings.

## Accomplished
- Left-aligned controls, preserving their previous visual order.
- Removed extra 8px top padding only; horizontal/bottom padding unchanged.
- Added/configured alignment tests for compact, comfortable and enlarged headers.
- Header clicks, workspace drag persistence and custom-TOML hover regressions pass.
- Format/check, 151 tests (8 opt-in ignored), strict Clippy and release/.app rebuild
  passed. Existing uncommitted changes preserved.

## Next Steps
Inspect the updated native desktop layout; no manual visual test claimed.

## Relevant Files
- crates/ui/src/lib.rs — header layout, margin and regression tests.
- docs/SETTINGS.md — current header alignment.
- target/Kiterm.app — rebuilt local app.

## Held-modifier workspace numbers — implementation record
What: show subtle right-aligned numeric workspace shortcut hints while the exact
configured modifiers are held, hiding them on release/focus loss/sidebar closure.
Why: user wants Cmd-held workspace numbers by default, respecting custom Option
or other modifier bindings.
Where: crates/keybindings/src/lib.rs, crates/ui/src/lib.rs and app tests.
Learned: deriving candidates through the same dispatcher avoids separate modifier
parsing, shows only actual numeric SelectWorkspace bindings (not Ctrl+tab-number
actions), and preserves Cmd+9's last-workspace semantics. Names reserve space for
badges, preventing overlaps; reordered workspaces get fresh positional hints.
Tests: default/custom/combined modifiers, extra modifier exclusion, release/focus/
collapsed state, 10-workspace last-item mapping, long-name ellipsis, reorder,
actual Option+1 dispatch and unchanged live PTY PIDs pass. App visual assertions
are scoped to the sidebar to avoid confusing terminal output digits with badges.
Engram tools unavailable; recording the feature decision and verification here.

## Goal
Reveal workspace number hints while holding the configured selection modifiers.

## Instructions
Default Cmd must work; custom Option/combined modifier configurations must be
respected. Hints are temporary and only appear in the open, focused sidebar.

## Discoveries
The dispatcher already owns exact modifier matching and differentiates workspace
selection from Ctrl+number terminal-tab selection. Reusing it prevents drift.
Workspace slot 9 is last-workspace, not necessarily row nine.

## Accomplished
- Added held_workspace_hints using the same validated dispatcher and active config.
- Sidebar paints right-aligned actual numeric keys, reserving label space.
- Hints hide on release, wrong/extra modifiers, focus loss or sidebar collapse.
- Current workspace order determines hint targets; direct slot hints take priority
  over the alternative last-workspace hint for short workspace lists.
- Added modifier/configuration, 10-row mapping, reorder, text overlap and live PTY
  regressions. Holding modifiers alone does not select workspaces or send input.
- Format/check, 155 tests (8 opt-in ignored), strict Clippy and release/.app rebuild
  passed. Existing changes preserved, no configuration or schema fields added.

## Next Steps
Inspect the native desktop interaction; no manual visual success claimed.

## Relevant Files
- crates/keybindings/src/lib.rs — held-modifier numeric workspace hints/tests.
- crates/ui/src/lib.rs — transient number painting and geometry/state tests.
- crates/app/src/tests.rs — live-session/configured Option selection regression.
- docs/SETTINGS.md — modifier hints and last-workspace behavior.
- target/Kiterm.app — rebuilt local app.

## Collapsed workspace icon rail — implementation record
What: replaced the collapsed sidebar chevron strip with a 44px rail of clickable
workspace icons, active state, hover details and modifier-held numeric shortcuts.
Why: user wants workspaces accessible while collapsed, unchanged expanded view,
and an identical toggle icon in both presentations.
Where: crates/ui/src/lib.rs, crates/app/src/tests.rs, docs/SETTINGS.md.
Learned: minimal stacked-window glyphs can be native vector strokes without
assets/dependencies. Sharing the existing sidebar control renderer keeps expanded
geometry unchanged and makes both toggle glyphs identical. Fixed egui panel
minimums include inner margins but frame stroke adds 2px; tested outer rail is
44px. A wheel/trackpad-scrollable, scrollbar-free rail leaves room for both icons
and numbers. Previously hidden-on-collapse number tests were updated to the new
explicit requirement, not removed.
Tests: icon presence, active color, workspace/toggle clicks, normalized identical
toggle shapes, 44px rail, configured Option hints, state/order compatibility and
live PTY preservation/restored expanded width pass. Engram tools unavailable.

## Goal
Keep workspaces visible/selectable as icons when the sidebar is collapsed, retain
modifier-held numbers, and use the same toggle icon in both sidebar states.

## Instructions
Do not change the expanded sidebar. Create a minimal workspace icon consistent
with existing vector controls; preserve custom shortcuts and terminal sessions.

## Discoveries
Collapsed mode previously showed only a textual chevron and no workspace list.
The existing open toggle renderer can be reused unchanged. A 44px rail has enough
space for stacked-window icons and simultaneous numeric hints without labels.

## Accomplished
- Added a native stacked-window workspace glyph and a scrollable collapsed rail.
- Clickable workspace rows show active/hover states; tooltips include name,
  directory and actual configured selection bindings.
- Cmd/custom modifier hints now appear in both expanded and collapsed states.
- Both states share the exact same vector toggle control implementation.
- Expanded layout/order/fonts/actions are unchanged; expanded width restores.
- Added selectable-icon, glyph equality, modifier hint and live PTY regressions.
- Format/check, 157 tests (8 opt-in ignored), strict Clippy and release/.app rebuild
  passed. Prior changes preserved; no dependencies/assets/config fields added.

## Next Steps
Inspect the native collapsed rail and wheel/trackpad scrolling with many
workspaces; no manual desktop visual acceptance claimed.

## Relevant Files
- crates/ui/src/lib.rs — collapsed rail, workspace glyph, shared toggle and tests.
- crates/app/src/tests.rs — collapsed selection/custom hints/session preservation.
- docs/SETTINGS.md — current expanded/collapsed behavior.
- target/Kiterm.app — rebuilt local application.

## Fix collapsed-sidebar double divider — implementation record
What: disabled egui SidePanel's automatic separator for the collapsed rail, keeping
its existing custom 1px frame as the only divider.
Why: user reported a double line after adding the collapsed icon rail.
Where: crates/ui/src/lib.rs.
Learned: SidePanel draws its own separator independently of Frame.stroke. Regression
test reproduced two 1px strokes before the one-line fix, and verifies exactly one
after it. Rail width, margins, icons, active state, clicks and expanded UI unchanged.
Engram tools unavailable; recording completed bugfix here.

## Goal
Remove the duplicated divider from the collapsed sidebar.

## Instructions
Exactly one thin separator; no other style or behavior changes.

## Discoveries
The custom frame and automatic SidePanel separator each painted a 1px border.
A failing regression confirmed two strokes at the rail boundary before the fix.

## Accomplished
Disabled only the collapsed panel's automatic separator. Regression now counts
one 1px divider; icon selection/session regressions still pass. Format/check,
158 tests (8 opt-in ignored), strict Clippy and release/.app rebuild passed.

## Next Steps
Native visual inspection remains user-side; no manual desktop success claimed.

## Relevant Files
- crates/ui/src/lib.rs — one-line separator fix and regression.
- target/Kiterm.app — rebuilt local app.

## Correct actual collapsed-rail clipping — implementation record
What: removed the rail's full-frame stroke, set its declared/painted width to the
same 44px, preserved effective content offsets via margins, and paint one explicit
right-hand 1px separator inside the rail's clip rectangle.
Why: user still saw two lines after automatic separator removal. The prior test
counted shapes without accounting for clipping, so the previous visual claim was
too broad.
Where: crates/ui/src/lib.rs and crates/app/src/tests.rs.
Learned: full-app shape inspection showed a 44px frame clipped at x=42 while the
terminal started at x=44; this left a 2px unpainted gap and clipped the intended
border. Margin compensation preserves icon positions and header alignment.
Tests now verify actual clipped background coverage reaches the terminal edge
and the one separator is inside its clip, alongside existing glyph/click/PID
tests. Screenshot requested asynchronously; native visual confirmation pending.
Engram tools unavailable; recording corrected discovery and bugfix here.

### Full boundary completion
The full-app audit also found the first pane tab's own left border at x=45,
adjacent to the rail separator at x=43.5. For a header directly adjoining the
collapsed rail, that tab now keeps only its other three edges; expanded sidebar
and interior pane borders are unchanged. The composite regression checks short
header borders too, not only full-height lines, and passes together with the
existing pane-tab test.

## Goal
Resolve the still-visible collapsed-sidebar double line after the incomplete
automatic-separator fix.

## Instructions
One thin divider, including where the first pane header meets the rail. Do not
claim native visual verification without a screenshot.

## Discoveries
- Full-app inspection found a 44px rail rectangle clipped at 42px, leaving a 2px
  unpainted gap before the terminal. Previous shape-count tests ignored clipping.
- The first adjacent tab also drew its left border at x=45, beside the divider.
- Preserving effective margins while removing the full-frame stroke fixes clipping
  without moving icons, changing width or altering expanded-mode layout.

## Accomplished
- Declared rail width is now 44px, matching its outer painted/clip boundary.
- Frame has no stroke; one explicit clipped 1px vertical divider is painted.
- Only the first tab adjoining a collapsed rail omits its duplicate left edge;
  its other edges and all expanded/interior-pane borders are retained.
- Added full-application regression for clipped fill coverage, separator visibility
  and both short-header/full-height vertical strokes near the boundary.
- Format/check, 159 tests (8 opt-in ignored), strict Clippy and release/.app rebuild
  passed. Existing icon selection, custom hints and live-session tests pass.

## Next Steps
User must fully restart the rebuilt target/Kiterm.app. Screenshot requested
asynchronously; actual native visual confirmation remains pending.

## Relevant Files
- crates/ui/src/lib.rs — rail geometry/explicit separator/adjacent tab edge.
- crates/app/src/tests.rs — full composition clipping/border regression.
- target/Kiterm.app — rebuilt local application.

## Default width for two-column dashboards — change record
What: increased default client width from 1180 to 1200 logical pixels for both the
main viewport and new windows; retained the 760px height and existing minimum size.
Why: user wants the smallest default increase that lets AI/Git panels show two
columns. Their existing responsive tests explicitly pass at 1200px.
Where: crates/app/src/main.rs (two existing with_inner_size values only).
Learned: dashboard breakpoint uses available panel content width (1160px), so
window width must also cover panel margins/scroll area. No responsive thresholds
or sidebar layouts need changing. Existing two-column/narrow-window tests pass.
Engram tools unavailable; recording this default-size decision here.

## Goal
Slightly enlarge Kiterm's default window so AI and Git dashboards initially use
two columns without changing responsive behavior.

## Instructions
Smallest sufficient width increase; leave height and narrow-window behavior alone.

## Discoveries
Both dashboards already test two-column behavior at a 1200px viewport. The previous
1180px default left too little space after panel margins.

## Accomplished
Changed only two initial viewport sizes in main.rs: 1180x760 -> 1200x760 for root
and newly created windows. Minimum size and responsive breakpoints unchanged.
Existing two-column/stacked tests, full 159-test suite (8 opt-in ignored),
format/check, strict Clippy and release/.app rebuild pass.

## Next Steps
Restart target/Kiterm.app to use the new initial size. Native visual inspection
was not performed in this session.

## Relevant Files
- crates/app/src/main.rs — root and child default viewport widths.
- target/Kiterm.app — rebuilt local application.

## AI token bar chart date presets — implementation record
What: replaced the fixed last-30-days AI chart with the selected start/end range,
matching aggregate/model metrics. Chart caption now shows exact dates. Year
navigation selects Year and rolling presets return to the current year, as Git does.
Why: user noticed AI bar charts ignored the time presets that Git respected.
Where: crates/ui/src/ai_usage.rs; docs/AI_USAGE.md.
Learned: daily bar count, maximum/scaling and inter-bar spacing must all derive
from the selected dates. A fixed 2px gap can make year bars negative-width; gaps
now scale with bar width as in the Git chart.
Tests: 1/7/30/365/366-day charts, excluded out-of-range data/scaling, positive year
bar widths, exact captions, year-arrow -> Year and rolling preset -> current-year
interactions pass. No collectors, billing/quota calculations or Git UI changed.
Engram tools unavailable; recording completed bugfix here.

## Goal
Fix the AI usage daily bar chart so it respects the selected date presets like
the Git panel does.

## Instructions
Use the actual Today/7 days/30 days/Year interval; preserve provider filters,
existing layout and data collection.

## Discoveries
The AI chart hardcoded a 30-day series and caption even though totals/models
already used start/end. Year navigation also left rolling presets selected.

## Accomplished
- Chart now uses the same selected start/end dates as totals and model details.
- Exact date caption replaces the misleading fixed last-30-days label.
- Changing year selects Year; rolling presets return to current year.
- Bar spacing/count/scaling adapt to 1/7/30/365/366 days and exclude outside data.
- Added direct geometry/scaling tests and actual preset/year mouse UI regressions.
- Format/check, 161 tests (8 opt-in ignored), strict Clippy and release/.app rebuild
  passed. No Git, collector, quota, keyboard or workspace behavior changed.

## Next Steps
Restart target/Kiterm.app to inspect the updated chart. Native visual acceptance
was not performed here.

## Relevant Files
- crates/ui/src/ai_usage.rs — date-driven chart, period/year selection and tests.
- docs/AI_USAGE.md — selected interval behavior.
- target/Kiterm.app — rebuilt local app.

## Recovery — SSH headers and pane search (in progress)
Engram session/context tools are unavailable. SSH foreground argv detection,
transient header identity, Cmd+F action/default migration and pane-local find UI
are implemented. Core literal Unicode/scrollback search test passed. App find
focus integration test needs rerunning after Area sizing/focus fixes; SSH test
needs rerunning after canonical-path assertion fix. Full checks/build pending.
No HOME config modified; custom shortcut lists remain explicit. No native visual
or authenticated remote acceptance claimed. New files: app/src/search.rs and
platform/src/ssh.rs. Preserve all prior uncommitted changes.

### SSH headers and find — implementation discoveries
- Headers previously rendered only Tab.directory; SSH keeps the local shell cwd.
  Foreground PTY process argv now provides transient SSH identity, separate from
  local cwd/persistence; real ssh/proxy-with-no-network test passes.
- Find uses Alacritty's existing regex search with escaped, case-insensitive
  literal input and existing selection highlight; no new dependencies/parser.
- Cmd+F opens a pane-local, top-right egui Area. Input must request focus across
  the first Area sizing pass; otherwise search text leaks into terminal routing.
  Real PTY + egui regression now passes (query/Enter never satisfy shell read).
- Config keeps explicit custom shortcut lists; only exact old defaults migrate.

## Goal
Show foreground SSH identity in terminal headers and implement pane-local Cmd+F.

## Instructions
Keep existing Rust architecture and working features; small scoped changes, no
new dependencies. Preserve all earlier uncommitted changes and personal TOML.

## Discoveries
- SSH leaves local shell cwd unchanged, so directory-only headers cannot identify
  remote sessions. Foreground PTY argv distinguishes direct OpenSSH clients.
- Alacritty already provides scrollback regex search; escape the query for literal,
  case-insensitive matching and use its selection/scroll-to-point for highlighting.
- egui Area has a sizing pass: retain pending field focus until actually acquired.
  Clear editing flags for inactive terminals/modals to preserve shell input routing.
- Search origins follow Alacritty's rotated selection when live output scrolls.
- Explicit custom keybinding arrays replace defaults and must stay untouched.

## Accomplished
- Transient, non-persisted SSH destination header; local cwd retained. macOS sysctl
  and Linux proc argv paths isolated in platform/ssh.rs; neither credential nor
  SSH config files read. Exit restores local header. Host aliases shown as entered.
- Cmd+F Find action/default and exact legacy-default migration, configurable TOML.
- Small themed top-right find panel, independent per terminal; literal Unicode
  scrollback search, current-match highlight, next/previous buttons, Enter/
  Shift+Enter, Esc close. Field query/Enter never sent to the shell.
- Real SSH foreground test with sleep ProxyCommand (no network/auth), persistence
  identity exclusion, real PTY+egui search/input isolation, pane/tab independence,
  literal Unicode/case-insensitive/wrap/live-output tests pass.
- cargo fmt/check, workspace tests: 168 passed, 0 failed, 8 opt-in ignored; strict
  all-target Clippy and release/.app bundle build passed; git diff --check clean.
- Isolated native release process launched and stayed running until stopped via
  Ctrl+C. Existing macOS LaunchServices/XPC warnings emitted. No manual visual
  acceptance or authenticated SSH connection was performed.

## Next Steps
Restart target/Kiterm.app and visually check headers/find. Custom shortcut lists
need an explicit Cmd+F -> find binding in Settings or TOML (documented example).
Linux runtime, wrappers/tmux/nested SSH and SSH alias resolution are unverified/
unsupported by direct foreground identity detection. No HOME config changed.

## Relevant Files
- crates/platform/src/ssh.rs, platform/src/lib.rs — native argv/SSH identification.
- crates/pty/src/lib.rs — foreground process identity accessor.
- crates/terminal/src/lib.rs — literal search, selection/navigation, remote accessor.
- crates/workspace/src/lib.rs, crates/ui/src/lib.rs — transient remote tab header.
- crates/app/src/search.rs, main.rs — find bar, shortcut and keyboard routing.
- crates/app/src/tests.rs — actual PTY/SSH and headless GUI regression tests.
- crates/keybindings/src/lib.rs, config/src/lib.rs — Find defaults and migration.
- config.example.toml, docs/SETTINGS.md — behavior, custom shortcut, limitations.
- target/Kiterm.app — rebuilt local bundle (ignored artifact).

Engram tools were unavailable; session summary and discoveries recorded here.

## Goal
Replace missing previous/next search glyphs with small arrows.
## Discoveries
- Arrow text glyphs depend on the selected UI font and can render as squares.
## Accomplished
- crates/app/src/search.rs now paints small up/down vector chevrons in compact
  buttons; no font dependency, shortcut or navigation behavior changes.
- Engram tools unavailable; recording this bugfix here.
## Next Steps
Run formatting, find regression tests and rebuild the local .app.
## Relevant Files
- crates/app/src/search.rs — vector previous/next match arrows.

### Search arrow validation
Formatting and both find/input-isolation regression tests pass. Release build
and target/Kiterm.app rebuilt successfully. Native visual review not performed.
Next: restart Kiterm to inspect small vector arrows. Only search.rs and this
session log changed for this follow-up; previous uncommitted changes preserved.

## Goal
Align all three find controls and reduce their icons.
## Instructions
Only adjust the search buttons; preserve search behavior and existing changes.
## Discoveries
The close control was a font-sized small_button while previous/next used larger
uniform buttons. Mixing these sizes caused inconsistent alignment/appearance.
## Accomplished
search.rs uses the same sized empty button for previous, next and close. All
icons are vector-drawn at their button centers: 6x3 arrows, 5x5 close cross.
Added a rendered-geometry test for small icons, equal centers and spacing.
Engram tools unavailable; recording completed bugfix here.
## Next Steps
Run find regression tests, Clippy and rebuild target/Kiterm.app.
## Relevant Files
- crates/app/src/search.rs — equal button sizing and smaller vector icons.
- crates/app/src/tests.rs — icon alignment/size regression.

### Final alignment validation
The new rendered-geometry test initially caught a real 2px drift between equal
add_sized buttons: nested egui allocations can expand and shift the row. Fixed
with exact 20x18 click allocations and themed backgrounds; all three icons now
share a vertical center and equal horizontal spacing. 3 find tests pass, strict
App all-target Clippy passes, release/.app rebuilt; diff check clean. Visual
acceptance pending user restart. No other behaviors/styles changed.

## Goal
Reverse expanded sidebar header icons: collapse first, new workspace second.
## Instructions
Only change expanded order; leave collapsed sidebar unchanged.
## Accomplished
Swapped the two action entries in crates/ui/src/lib.rs. Updated the existing
sidebar tooltip regression to target the now-leftmost collapse control.
Engram tools unavailable; recording this UI change here.
## Next Steps
Run sidebar regressions and rebuild the local bundle.
## Relevant Files
- crates/ui/src/lib.rs — expanded header icon order only.
- crates/app/src/tests.rs — tooltip target follows new leftmost icon position.

### Sidebar icon order validation
Format check and all 4 sidebar regressions pass. Release/.app rebuilt; collapsed
sidebar unchanged. Next: restart Kiterm to see collapse then new workspace.

## Terminal daily-use interactions — in progress
Engram tools unavailable. Implementing exactly requested multi-click selection,
Cmd-click links, escaped file drops and international/accent text input.
Discoveries: only drag selection existed; no drop handler or terminal IME output
was provided. Alacritty already supports semantic/logical-line selection and
combining cells. Reusing these, not writing another parser. Only HTTP(S) links
are opened (including OSC 8); arbitrary URI schemes are rejected. File paths
are POSIX single-quoted, with quotes escaped and control/invalid UTF-8 rejected.
No HOME/config changes, dependencies, emoji work or unrelated improvements.
### Interaction fixes verified so far
- Headless App + actual PTY tests pass for double/triple clicks, Cmd-click browser
  request, drop targeting with quoted arguments/no Enter, and native composition/
  Option/AltGr event routing. Added shell-roundtrip and unsafe path rejection tests.
- A renderer regression exposed missing combining glyphs (e.g. diaeresis) in the
  embedded font and full-width advances for marks. Multiple marks now share the
  base anchor; added a 46 KiB OFL-licensed marks-only fallback subset, no new Rust
  dependency or runtime download. Font selection priority remains unchanged.
- Renderer regression now verifies accent glyph availability and actual ink
  geometry rather than assuming egui's galley width reflects terminal width.
- Remote HTTP(S)/OSC 8 links only open on explicit modifier-click; executable/
  file schemes rejected. Full native/keyboard-layout manual acceptance pending.

## Goal
Implement working double/triple-click selection, Cmd-click links, escaped native
file drops and international/accent/combining-character input.

## Instructions
Exactly the requested daily-use interactions; no emoji features, new crates,
HOME changes or unrelated refactoring. Preserve all prior uncommitted changes.

## Discoveries
- Previously only drag selection existed. Alacritty semantic/line selection
  already handles Unicode, logical soft-wrap boundaries and scrollback.
- Terminal widgets never emitted egui IMEOutput, so native composition was not
  enabled. Committed text must be separated from preedit/control-key encoding;
  AltGr-produced text must not also generate control bytes. Composition belongs
  to its original terminal, not whichever pane is focused when Commit arrives.
- Alacritty stores combining marks correctly, but font glyph coverage/advances
  caused rendering failures. A small marks-only fallback and per-cell base/mark
  anchoring fix missing accents and spill into neighboring cells. No text bytes
  are normalized or rewritten in the PTY, selection or copy path.
- Two older UI tests still expected pre-swap sidebar icon positions. Updated only
  those expectations after reporting the issue; sidebar behavior unchanged here.

## Accomplished
- Double click selects words; triple click selects logical lines using existing
  emulator selection types. App event tests and scrollback/wrapped-line tests.
- Explicit Cmd-click (Ctrl-click on Linux) requests the default browser for
  printed HTTP(S) URLs and OSC 8 web links, including soft wraps. Other URI
  schemes rejected. No shell command is used to launch a URL.
- Native dropped files/directories insert POSIX single-quoted arguments in the
  drop target pane (focused pane if OS provides no pointer), never Enter.
  Apostrophes/spaces/metacharacters/Unicode roundtrip in real sh tests; control
  characters/non-UTF-8 are rejected, not corrupted. No automatic SSH transfer.
- Native IME candidate anchor/preedit feedback at terminal cursor, commit-only
  PTY writes; Option/AltGr event paths tested. Pending composition cannot block
  or leak into another pane. Existing shell controls/shortcut regressions pass.
- Embedded 46 KiB Kiterm Marks subset derived from IosevkaTerm NF Regular; OFL
  license/copyright/source checksums and reproduction command in assets/fonts.
  No build/runtime font download or HarfBuzz requirement, no new Rust dependency.
- cargo fmt/check, 180 workspace tests passed / 0 failed / 8 opt-in ignored,
  strict workspace all-target Clippy and release/.app bundle build passed.
- git diff --check clean. Isolated release native smoke stayed running until
  stopped with Ctrl+C; existing macOS LaunchServices/XPC warnings persisted.

## Next Steps
Restart target/Kiterm.app and manually exercise Finder drops, default browser and
physical keyboard layouts/dead keys. Native visual and physical input acceptance
has not been performed; Linux X11/Wayland behavior remains unverified. Quoting is
for POSIX-compatible shells; complex-script shaping/emoji are out of scope.

## Relevant Files
- crates/app/src/main.rs — click selection/link handling, native composition.
- crates/app/src/input.rs — drop targeting/quoting and shell-roundtrip tests.
- crates/app/src/tests.rs — actual PTY + headless event regressions.
- crates/terminal/src/lib.rs — emulator semantic/line selection and safe web links.
- crates/renderer/src/lib.rs — combining fallback/mark anchoring and ink tests.
- assets/fonts/KitermMarks.ttf, LICENSE-KitermMarks.txt, README.md — fallback/license.
- crates/ui/src/lib.rs — two sidebar test expectations follow requested icon order.
- README.md — supported interactions and explicit limitations.
- target/Kiterm.app — rebuilt local artifact, ignored by Git.

Engram tools unavailable; discoveries and final session summary recorded here.

## Performance work — first stage
Starting from clean commits 93ec45a/143702c/179aad9. Preserve behavior first:
no history truncation, process suspension, shortcut/config changes or new crates.
Engram tools unavailable. Added one immutable shared visible-grid snapshot per
emulator, invalidated on parser output, selection/search/scroll/resize and options.
Cursor focus/blink is paint-only so it does not clone cached cells. Reapplying
unchanged configuration does not invalidate. Hidden-cache release and wake gating
are the next stage; regression and final workspace checks remain mandatory.

### Performance design decisions
- Snapshot caching shares immutable visible cells; cursor blink/focus stays a
  renderer flag, never a clone/mutation of the cached vector. Unchanged settings
  and same-size resize are no-ops. Initial 1000-reuse/invalidation test passes.
- PTY output consumers indicate whether a wake is needed. Hidden terminal bytes
  are always parsed, but ordinary output does not request GUI frames. Protocol
  replies/title notifications remain wake-enabled and EOF always wakes.
- Visual wakeups are coalesced until the next session poll. Unhandled emulator
  notifications (already ignored, including OSC52) no longer occupy a queue.
- Hidden terminals discard only their derived visible-grid cache, not history or
  running processes. Active workspace tabs/zoom/minimization drive visibility.

### Performance second-stage findings
- Ordinary local macOS processes now skip argv inspection using proc_pidpath;
  SSH and denied inspection retain the previous behavior/cadence. No stale PID
  or TTL identity cache was introduced.
- Metrics publish one immutable shared history per sample; frames/windows share
  it rather than cloning all 60 samples. Tests assert 1000 reads share storage.
- AI provider cards reuse the all-provider total rather than rescanning for each
  card. Full AI aggregation caching is deliberately deferred.
- Snapshot microbenchmark (debug, isolated real quiet PTY): 500 requests at
  120x40 cells, cached 18 us vs forced rebuild 368.8845 ms. This measures only
  snapshot construction, not global CPU/RSS/FPS. No overall percentage claimed.
- Regression fixtures were made deterministic with a shell readiness handshake
  and quiet process: fixed sleeps allowed late shell prompts to corrupt test
  output under parallel runs. Production shell startup was not altered.

## Goal
Implement conservative CPU/allocation optimizations while preserving the working
terminal. Baseline is committed state 179aad9; no commits made by this session.

## Instructions
Reliability first. No process suspension/history truncation, changed shortcuts,
new dependencies or settings/HOME edits. Do not equate microbenchmarks to idle
CPU/RSS improvement guarantees. Work incrementally with regression checks.

## Discoveries
- A single immutable grid snapshot can serve repeated frames; invalidation must
  include parser output, selection/search/scroll, resize, focus and configuration.
  Cursor blink belongs in rendering, not mutation/cloning of cached cell vectors.
- Visibility must not suppress terminal protocol replies or EOF. Repaint requests
  are coalesced, and wake callbacks happen outside the emulator mutex to avoid
  lock-order issues with the UI context.
- Hidden derived caches can be discarded without touching emulator/history state.
- Footer history previously cloned 60 samples per frame/window; sharing one
  published immutable vector per sample removes those repeated deep copies.
- Local macOS shells need no full 128 KiB argv lookup for SSH identity. Executable
  path prefilter preserves SSH lookup/cadence and denied-inspection fallback.
- Shell startup/SIGWINCH output made old fixed-sleep emulator tests flaky. Quiet
  real-process handshakes make fixture contents deterministic, production intact.

## Accomplished
- Shared, fully invalidated visible-grid snapshots; unchanged configuration/no-op
  resizes retain cache. Renderer gets an independent cursor-visible flag.
- Active tabs/panes/workspace/zoom/minimization drive visibility; inactive cache
  release, hidden ordinary output parsing without visual wakes, coalesced bursts.
- Protocol/title events still notify; hidden EOF always wakes. Already-unhandled
  emulator notifications no longer enter the message queue.
- Metrics shared across frames/windows; redundant per-provider all-total AI scans
  removed. macOS SSH fast path avoids argv allocation for ordinary local jobs.
- Tests assert 1000 shared snapshot reads, all invalidations, 100 identical App
  frames, weak-reference cache release, tab/workspace/zoom/minimize restoration,
  hidden history preservation, protocol replies, 64 KiB burst coalescing and EOF.
- Format/check, workspace tests: 183 passed, 0 failed, 9 opt-in ignored; strict
  all-target Clippy and release/.app build passed. git diff --check clean.
- Separately ran/passed real shell commands/resize/session independence and Vim
  input/resize/alternate-screen restoration PTY tests, plus the opt-in benchmark.
- Snapshot microbenchmark (debug only): 500 requests at 120x40 cells, cached 18 us
  vs forced rebuild 368.8845 ms. Not an overall CPU/RSS/FPS claim.
- Isolated native release process launched and stayed running until stopped with
  Ctrl+C. Existing macOS LaunchServices/XPC warnings; no manual visual acceptance.

## Next Steps
Restart target/Kiterm.app and validate native daily use. Real idle CPU/RSS and
many-terminal profiling, Linux runtime validation and visual acceptance remain.
Periodic live footer/metadata work still exists. No global memory cap/compression,
full AI aggregation cache, reduced metadata cadence or async persistence added.
History remains unchanged; optional further optimizations should be separate.

## Relevant Files
- crates/terminal/src/lib.rs — snapshot cache/invalidation, visibility/coalescing.
- crates/pty/src/lib.rs — conditional output wakes, unconditional EOF notification.
- crates/app/src/main.rs — visibility tracking/minimized rendering/shared metrics.
- crates/renderer/src/lib.rs, app/src/settings.rs — paint-only cursor visibility.
- crates/platform/src/metrics/mod.rs — shared immutable sample publication.
- crates/platform/src/ssh.rs — native executable fast path for non-SSH processes.
- crates/ui/src/ai_usage.rs — reuse all-provider total across cards.
- crates/app/src/tests.rs — no-change frames and visibility/cache regression.
- docs/PERFORMANCE.md — scope, reproducible benchmark and deliberate limits.
- target/Kiterm.app — rebuilt local bundle (ignored artifact).

Engram tools unavailable; mandatory discoveries/session summary recorded here.

## Scrollbar implementation — in progress
Engram tools unavailable. Added a 3px themed, pane-local overlay that fades after
1s hold + 0.3s fade, with drag/track-click navigation to real emulator offsets.
Config scrollbar_visible defaults true and is editable in Settings/Interface;
TOML/JSON keep the flag. Snapshot carries small read-only scroll metadata; no
history copy, PTY width change, process restart or permanent animation added.
Targeted geometry/fade, actual UI drag/wheel/settings-save/persistence, no-resize,
alternate-screen/history and legacy-config tests pass. Prior uncommitted CPU/
memory optimizations are preserved. Full workspace/build validation pending.

## Goal
Add a minimal, transient terminal scrollbar and a Settings visibility toggle.

## Instructions
Thin/subtle pane-local scrollbar, visible while scrolling, user can turn it off.
Preserve the uncommitted CPU/memory optimizations and existing terminal features.
No HOME config edits, dependencies or persistence schema changes.

## Discoveries
- Existing emulator history/offset can drive an overlay without reserving columns
  or changing PTY dimensions. Small scroll metadata is part of the shared snapshot.
- Interaction and drawing must be separated: paint after terminal backgrounds so
  the overlay remains visible even with zero terminal padding; avoid selecting
  text while dragging the scrollbar. Fade scheduling stops entirely once hidden.

## Accomplished
- 3px themed scrollbar at the right of each terminal, proportional/minimum thumb,
  1s hold + 0.3s fade, hover/drag keeps it visible. No permanent track background.
- Thumb dragging and track clicks move real scrollback; mouse wheel continues
  working over the bar. No history/alternate-screen bars when unavailable.
- Settings/Interface checkbox, default enabled: scrollbar_visible TOML/JSON flag.
  Save applies immediately without restart; legacy config defaults correctly.
- Added actual egui wheel/drag/expiry/settings-save/TOML/JSON persistence test with
  a real PTY, geometry/fade tests, scroll-state/cache/clamping/alternate-screen
  tests. Verified same grid dimensions/process ID and no accidental selection.
- Format/check, 188 workspace tests pass, 0 failed, 9 opt-in ignored; strict
  all-target Clippy and release/.app bundle build pass; diff check clean.

## Next Steps
Restart target/Kiterm.app and visually check mouse/trackpad appearance. Native
visual/hardware acceptance and Linux runtime tests were not performed here.
Prior performance changes remain uncommitted, preserved alongside this feature.

## Relevant Files
- crates/app/src/scrollbar.rs — transient geometry/interaction/painting and tests.
- crates/app/src/main.rs — overlay integration, no grid resizing changes.
- crates/app/src/settings.rs — Interface toggle and preview scroll metadata.
- crates/config/src/lib.rs — enabled default/serde field/legacy roundtrip tests.
- crates/terminal/src/lib.rs — read-only scroll metadata and clamped navigation.
- crates/renderer/src/lib.rs — preview/test snapshot initializer metadata only.
- crates/app/src/tests.rs — actual scrollbar UI/settings/persistence regression.
- config.example.toml, docs/SETTINGS.md — flag and behavior documentation.
- target/Kiterm.app — rebuilt local bundle (ignored artifact).

Engram tools unavailable; mandatory session summary/discoveries recorded here.

## Collapsed sidebar panel actions — in progress
Engram tools unavailable. Added centered AI/Git controls below the toggle only in
collapsed mode, keeping the 44px rail and expanded header unchanged. Reuses the
existing panel glyphs with 1px monochrome muted/foreground strokes and existing
sidebar hover/button sizing. Routes existing ToggleAiUsage/ToggleGitPanel actions;
tooltips use the configured shortcuts. No new shortcuts, panel logic, color or
workspace/session behavior added. Prior performance/scrollbar changes preserved.

### Collapsed panel icon integration verified
Glyph routines now paint into a provided rectangle/painter: panels keep their
original 14px allocation/color/stroke; sidebar uses the same geometry with 1px
monochrome strokes and existing button padding. No nested hover widget is needed.
Headless actual mouse regression passes for both panels opening/closing via the
existing actions, custom shortcut tooltips, 44px rail width, centered glyphs,
monochrome strokes, unchanged expanded header and preserved active PTY/tab.
Tooltip tests disable the pointer-still timing requirement only in the test;
production tooltip timing/placement was not changed.

## Goal
Add minimal AI usage/Git panel controls to the collapsed sidebar header.
## Instructions
Collapsed mode only; monochrome, existing sidebar button style, reuse panel
icons/actions, preserve all prior uncommitted performance/scrollbar changes.
## Discoveries
Existing glyphs can be painted into a supplied rectangle without a nested UI
allocation. Keep panel allocation/color/stroke unchanged and pass 1px monochrome
stroke only for sidebar icons; all tooltips use current configured keybindings.
## Accomplished
- Added vertically centered AI/Git controls below the toggle in the 44px rail.
- Existing ToggleAiUsage/ToggleGitPanel actions open/close the same global panels.
- Expanded header, workspace behavior, keybindings and panel styles unchanged.
- Added real egui mouse/action/tooltip/glyph geometry/color/session regression.
- Format/check, 189 tests passed, 0 failed, 9 opt-in ignored, strict workspace
  all-target Clippy and release/.app rebuild passed; diff check clean.
## Next Steps
Restart target/Kiterm.app for native visual acceptance (not performed here).
## Relevant Files
- crates/ui/src/lib.rs — collapsed controls and existing button renderer.
- crates/ui/src/ai_usage.rs — shared AI glyph, unchanged panel appearance.
- crates/ui/src/git_panel.rs — shared Git glyph, unchanged panel appearance.
- crates/app/src/tests.rs — mouse/tooltip/monochrome/preserved-session regression.
- target/Kiterm.app — rebuilt local bundle (ignored artifact).
Engram tools unavailable; mandatory session summary recorded here.

## Sidebar correction and version 1.1.0 — in progress
User clarified AI/Git controls must be visible only with the sidebar expanded.
Moved them after Toggle sidebar/New workspace in the existing horizontal header;
collapsed rail is restored to its previous toggle/workspace icons. Updated mouse/
monochrome/tooltips/visibility regression accordingly; existing controls unchanged.
Git glyph alignment uses its bounding-box center rather than the asymmetric
node centroid in the test.

Version was hardcoded independently in workspace Cargo.toml, runtime bundle
metadata and the macOS packaging script. Workspace now declares 1.1.0;
CARGO_PKG_VERSION feeds runtime metadata, and cargo pkgid feeds the bundle script.
Both CFBundleShortVersionString and CFBundleVersion derive from Cargo. Cargo.lock
updates only local workspace package versions, not third-party dependency versions.
Persistence schema stays version 2. Engram tools unavailable; recording decision
here. Full tests/build and final bundle metadata verification pending.

## Goal
Set Kiterm to 1.1.0 with one version source and finish expanded-only panel icons.
## Instructions
AI/Git icons only in the OPEN sidebar, next to collapse/new workspace. Preserve
all previous uncommitted changes. Application release version must be 1.1.0.
## Discoveries
The release version was independently hardcoded in Cargo, the shell bundle script
and runtime-generated Info.plist. Cargo pkgid and CARGO_PKG_VERSION let both bundle
paths use the workspace version without Python/jq/build dependencies.
## Accomplished
- Workspace/Cargo.lock local package versions are 1.1.0, third-party deps unchanged.
- Both macOS version keys derive from Cargo in script and runtime bundle metadata.
- AI/Git controls now appear only in the expanded horizontal header, after the
  existing collapse/new controls; collapsed rail restored. Monochrome styles and
  custom-keybinding hints retained. Updated actual mouse/geometry test passes.
- Format/check, 189 tests passed, 0 failed, 9 opt-in ignored; strict all-target
  Clippy, release build and .app rebuild pass; diff check clean.
- Verified final Info.plist short/build version both 1.1.0 via PlistBuddy and
  cargo pkgid reports kiterm-app@1.1.0. Persistence schema remains version 2.
## Next Steps
Restart target/Kiterm.app to use 1.1.0 and see AI/Git in the OPEN sidebar header.
Native visual validation not performed. No commits or HOME config changes made.
## Relevant Files
- Cargo.toml, Cargo.lock — canonical 1.1.0 workspace package version.
- scripts/bundle-macos.sh — bundle version from cargo pkgid.
- crates/app/src/main.rs — runtime Info.plist version from CARGO_PKG_VERSION.
- crates/ui/src/lib.rs — expanded-only AI/Git header controls.
- crates/app/src/tests.rs — corrected open/closed/action/tooltip assertions.
- target/Kiterm.app/Contents/Info.plist — rebuilt metadata, both versions verified.
Engram tools unavailable; mandatory session summary/discoveries recorded here.

## Recovery summary — quit confirmation (in progress)
Goal: confirm Cmd+Q/application-menu Quit, configurable in Behavior settings.
Added default-on confirm_quit, per-window pending modal with Cancel/Esc, guarded
central Quit action, and rerouted native terminate: menu item through dispatcher.
Native Quit key equivalent cleared so configurable shortcuts remain authoritative.
No processes are stopped on request/cancel; existing confirmed shutdown owns cleanup.
Tests/docs/build pending. Preserve all earlier uncommitted changes. Engram session
summary/context tools unavailable in this environment; recording recovery here.

## Decision — protect application Quit (default-on)
What: Added confirm_quit=true, compact Cancel/Quit modal and Behavior checkbox.
Why: Accidental Cmd+Q must not terminate all running terminal sessions.
Where: crates/config/src/lib.rs, crates/app/src/{main,settings,tests}.rs,
crates/platform/src/menu.rs, crates/platform/tests/native_menu.rs,
config.example.toml, docs/SETTINGS.md.
Learned: winit's native Quit menu directly invokes terminate: and can bypass
keyboard dispatch. Rerouted that menu item to the existing action channel and
cleared its key equivalent, keeping custom keybindings authoritative. Cancel/Esc
and repeated Quit preserve sessions and settings drafts; confirmed quit reuses
existing all-window persistence/PTY cleanup. Coalesced terminal input following
Quit is discarded, avoiding keystrokes leaking through a newly opened modal.
Dock/system termination, force-quit and ordinary window closing are separate
paths, unchanged. No new dependencies, HOME config changes or version bump.
Engram tools unavailable; decision/discovery recorded here instead.

## Goal
Protect accidental Cmd+Q/application-menu Quit with configurable confirmation.
## Instructions
Reuse workspace confirmation styling, compact modal, smallest scoped change.
Keep prior uncommitted changes intact; no HOME config or Git staging/commits.
## Discoveries
- AppKit's standard Quit terminate: bypasses app actions; rerouted retained native
  menu item into existing channel, restored original target/action/key on drop.
- Modal opening within coalesced events requires stopping remaining terminal input.
- An existing unrelated AI symlink-discovery test failed once in the full suite,
  then passed independently and in the complete retry. No AI code changed.
## Accomplished
- Default-on confirm_quit, Behavior checkbox, example TOML/docs, serde backward
  compatibility. Cancel initially focused; Cancel/Esc preserve PTYs/settings drafts.
- Confirmed Quit reuses existing all-window persistence and process teardown;
  disabling confirmation restores immediate Quit. Custom shortcut remains honored.
- Five quit tests cover safe cancellation, coalesced input, remapping, actual
  settings save/reload and multiwindow persistence/cleanup. Native AppKit menu
  harness passes (Quit dispatched once; target/action/key restored afterward).
- cargo fmt/check, strict all-target clippy and final workspace retry pass:
  194 tests passed, zero failed, nine opt-in ignored. Earlier transient AI test
  failure noted above, not silently ignored. Native menu opt-in passed separately.
- Release build and target/Kiterm.app rebuilt; strict codesign verification passes.
## Next Steps
User should restart target/Kiterm.app and visually check Cmd+Q confirmation.
Isolated direct bundle launch in this execution environment exited 1, then
aborted 134 without diagnostic output; no visual/native keyboard acceptance is
claimed. Native AppKit menu test passed with an OS LaunchServices warning.
Ordinary window closing, Dock/system termination and force-quit remain unchanged.
## Relevant Files
- crates/app/src/main.rs — pending modal, Quit routing, keyboard suppression.
- crates/app/src/settings.rs — confirm-before-quitting checkbox under Behavior.
- crates/app/src/tests.rs — five new focused quit tests.
- crates/config/src/lib.rs — default-on preference, legacy-config regression.
- crates/platform/src/menu.rs — native Quit rerouting, retained originals/cleanup.
- crates/platform/tests/native_menu.rs — real AppKit Quit/wake/restore validation.
- config.example.toml, docs/SETTINGS.md — preference and guarded exit paths.
- target/Kiterm.app — rebuilt local bundle (generated, not staged).
Engram tools unavailable; mandatory session summary stored in this file instead.

## Goal
Suggest task-based commits for the current uncommitted changes.
## Discoveries
Several tasks share app/main.rs, app/tests.rs, terminal/lib.rs, renderer/lib.rs
and config files. Whole-file staging would mix CPU/memory, scrollbar, Quit,
sidebar and version tasks; interactive staging is needed for strict task commits.
## Accomplished
Reviewed git status/diffs including the two untracked files. Prepared six scoped
commit groups, with interactive hunk selection for shared files. No staging,
commits or source changes performed. Engram tools remain unavailable.
## Next Steps
User selects matching hunks, reviews git diff --cached, and creates commits.
## Relevant Files
- docs/SESSION.md — session record; all pending source paths listed by git status.
