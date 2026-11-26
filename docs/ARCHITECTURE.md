> **Current pane-tab update:** see [PANE_TABS.md](PANE_TABS.md). Workspaces now own
> the split layout; each pane owns terminal tabs. Headers replace pane focus
> outlines and the global tab bar. Schema 2 migrates old state with a backup.
> Current workspace suite: 34 passed; earlier results/hierarchy below are historical.

> Current split-pane extension and tested results: [SPLIT_PANES.md](SPLIT_PANES.md).
> The dependency/network validation caveats below describe the initial session;
> compilation, tests, Clippy and release build now pass. Native GUI acceptance
> remains pending. Existing crate boundaries remain in place.

# Architecture and dependency choices

## Decisions

- Keep the requested eleven responsibility crates; each has executable logic.
  `app` owns live sessions by pane UUID separately from serializable workspace
  metadata. Workspace/layout contain no egui or GPU types.
- Use **eframe 0.32.3 with only its native wgpu backend** to integrate winit,
  egui input and GPU text atlas/rendering. This is additional Rust UI plumbing,
  not a replacement for winit/wgpu and not a web frontend. It avoids writing a
  bespoke glyph atlas or duplicating native window lifecycle handling for M1.
  No web target or web assets are supplied; the application uses `run_native`.
  Its published manifest requires winit 0.30.12 and wgpu 25. Kiterm explicitly
  enables wgpu 25.0.2 Metal/Vulkan/GLES/WGSL backends: disabling eframe defaults
  otherwise also disables native GPU backends.
- `portable-pty 0.9.0` owns OS PTYs. `alacritty_terminal 0.25.1` handles escape
  sequences, UTF-8, terminal grid, scrollback, alternate screen and selection.
  No custom ANSI parser and no external terminal executable is used as the UI.
- One blocking reader thread per PTY feeds its own mutex-protected emulator.
  No Tokio runtime. Rendering takes a short-lived owned snapshot. Inactive
  sessions continue reading/parsing; selection changes never own child handles.
- UI and keyboard actions reach one app action dispatcher. Native terminal keys
  are removed from egui's widget event stream before focus traversal can consume
  them. Modal name/directory editors instead receive normal egui input.
- Versioned JSON stores structure and preferences; TOML is optional explicit
  configuration. Invalid persisted state is not silently discarded.
- PTY termination sends SIGHUP to foreground and shell process groups on Unix,
  waits briefly, kills/reaps the shell if necessary. Reader threads are not joined
  indefinitely when detached descendants keep the slave descriptor open.
  This is not a process supervisor for intentionally detached daemons.

## Boundaries

| Crate | Responsibility / dependencies |
|---|---|
| app | Native launch; lifecycle, live sessions, actions; coordinates all crates |
| workspace | Workspace/tab state and invariants; layout, serde, UUID, chrono |
| layout | Serializable recursive binary pane/split tree; serde, UUID |
| pty | portable-pty child/read/write/resize/shutdown; no UI or emulator |
| terminal | Alacritty state, PTY integration, immutable renderer snapshot |
| renderer | Snapshot → egui cell background/text/cursor paint shapes |
| ui | Sidebar and tab bar → commands, no process/GPU resources |
| keybindings | Configurable shortcut matching → action enum; egui key types |
| config | Validated defaults and TOML loading |
| persistence | Schema validation, JSON load/atomic save |
| platform | Directories, shell defaults, installed fonts, system clipboard, native settings menu, system counters |

`renderer` does not know workspaces, tabs or PTY internals. GPU resources are
owned by eframe's wgpu integration, never by `WorkspaceManager`.

## Dependencies / API inspection

Core requested dependencies are in the root Cargo workspace manifest. Supporting
crates: egui/eframe (native Rust UI/text renderer), anyhow (errors), fontdb (system
font lookup), arboard (cross-platform clipboard), libc (isolated Unix PTY shutdown).
All application code is Rust; the optional bundle script is build tooling only.

API references inspected before/in conjunction with implementation:

- [eframe 0.32.3 native startup and wgpu feature](https://docs.rs/eframe/0.32.3/eframe/)
- [eframe raw input and shutdown hooks](https://docs.rs/eframe/0.32.3/eframe/trait.App.html)
- [portable-pty 0.9.0 PTY and child APIs](https://docs.rs/portable-pty/0.9.0/portable_pty/)
- [Alacritty 0.25.1 Term and renderable state](https://docs.rs/alacritty_terminal/0.25.1/alacritty_terminal/term/struct.Term.html)
- [egui 0.32.3 input events](https://docs.rs/egui/0.32.3/egui/enum.Event.html)
- [fontdb 0.23.0 font lookup](https://docs.rs/fontdb/0.23.0/fontdb/struct.Database.html)

The selected integration versions are pinned where APIs are tightly coupled.
**Compatibility has not been verified by compilation**: registry network access
was unavailable. No fabricated lockfile or successful build claim is included.
Rust 1.89 is the installed baseline; transitive resolution must still be checked.

## Implementation order

Model and persistence logic were implemented before final UI integration to keep
session identity stable across creation, switching and restore. This adjusts the
requested order because UI actions require those types. Repeated Cargo checks
were attempted between stages but were blocked by dependency resolution, not
ignored as successful. See VALIDATION.md for remaining acceptance work.
