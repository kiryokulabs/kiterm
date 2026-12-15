# Kiterm

Native Rust workspace-oriented terminal for macOS and Linux. Uses a real PTY and
`alacritty_terminal`, painted by egui over wgpu in a winit window. No browser,
webview, external terminal UI, Swift, Electron, Tauri, Docker, or async runtime.

**Pane-tab update:** every pane has its own path header and terminal tabs. Cmd+T
opens a terminal in the focused pane; there is no global terminal tab bar or pane
focus outline. Workspace tests, strict Clippy, checks and release build pass on
macOS and Linux (203 tests green on Linux x86-64). See [pane-tab
behavior and migration](docs/PANE_TABS.md); native visual acceptance still
requires a local desktop check.

## Build and run

Requirements: macOS or Linux (X11/Wayland) desktop session, Rust 1.89+; on macOS
Xcode Command Line Tools; on Linux a C toolchain, `pkg-config` and X11/Wayland
client development libraries for the windowing backend. Internet access for the
initial Cargo dependency download, a Metal- (macOS) or Vulkan/GLES-capable (Linux) GPU.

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
- Drag terminal text to select; **⌘C** copies, **⌘V** pastes. **Right-click** a
  terminal opens Copy / Paste and the pane split actions (on macOS, two-finger or
  Control+click).
- **⌘K** clears saved scrollback, not the visible screen.
- **⌘+**, **⌘=**, **⌘-**, **⌘0** adjust/reset terminal font size.
- Scroll wheel/trackpad scrolls history. TUI apps that request mouse tracking
  (modes 1000/1002/1003, e.g. opencode, vim with `mouse=a`) receive real X10/SGR
  wheel reports at the hovered cell; Shift+wheel always scrolls the local buffer.
  Other alternate-screen apps get arrow-key scrolling.
- Ctrl+C, Ctrl+Z and other unbound terminal control keys go to the PTY.
  Ctrl+D is reserved for pane closing instead of shell EOF.

### Default shortcuts on Linux

On Linux ⌘ (Super) is not delivered to applications by egui and most bare Ctrl
combinations belong to the shell, so the shipped defaults use two other groups:
the ⌘-level actions move to **Ctrl+Shift**, their shifted variants to
**Ctrl+Shift+Alt**, and navigation/pane motion to **Ctrl+Alt** (resizes add
Shift). Copy and paste follow the familiar keys: **Ctrl+C copies when text is
selected and sends SIGINT otherwise**, and **Ctrl+V pastes**; the explicit
**Ctrl+Shift+C / V** shortcuts do the same without ambiguity. Every other bare
Ctrl key (Ctrl+D, Ctrl+Z, Ctrl+A…) keeps reaching the PTY.

- **Ctrl+Shift+N**: new workspace · **Ctrl+Shift+Alt+R**: rename · **Ctrl+Shift+Alt+W**: close workspace (confirmed).
- **Ctrl+Shift+1…9**: select workspace · **Ctrl+Alt+[ / ]**: previous/next workspace.
- **Ctrl+Shift+D** / **Ctrl+Shift+Alt+D**: split right / down · **Ctrl+Alt+arrows**: pane focus ·
  **Ctrl+Shift+Alt+arrows**: resize divider · **Ctrl+Shift+Alt+H**: flash · **Ctrl+Shift+Alt+Enter**: zoom · **Ctrl+Shift+Alt+=**: equalize.
- **Ctrl+Alt+X** or **Ctrl+Shift+W**: close pane/tab · **Ctrl+Shift+Alt+T**: reopen last closed.
- **Ctrl+Shift+T**: new tab · **Ctrl+Shift+[ / ]**, **Ctrl+Tab / Ctrl+Shift+Tab**: previous/next terminal · **Ctrl+1…9**: select tab.
- **Ctrl+Alt+B**: sidebar · **Ctrl+Alt+E**: edit description · **Ctrl+Shift+Alt+N** / **Ctrl+Shift+Alt+Q**: new/close window ·
  **Ctrl+Alt+F**: fullscreen · **Ctrl+Shift+Q**: quit.
- **Ctrl+C / Ctrl+V** or **Ctrl+Shift+C / V**: copy / paste · **Ctrl+Shift+K**: clear scrollback · **Ctrl+Shift+F**: find ·
  **Ctrl+Shift+G**: git panel · **Ctrl+Shift+J**: AI usage.
- **Ctrl+Shift+,**: settings · **Ctrl+Shift+Alt+,**: reload configuration.
- **Ctrl+= / +**, **Ctrl+-**, **Ctrl+0**: font size up/down/reset.

**Right-click** inside a terminal opens the pane context menu: Copy, Paste,
split right/down, equalize splits, pane zoom and (multi-pane) close pane.

Mouse wheels and trackpads scroll without the "one notch, several dribbling
frames" feel: raw wheel events are consumed directly per frame (one Line-unit
notch = exactly that many reported lines or scrollback steps), independent of
repaint scheduling.

`Cmd` remains a valid token in custom bindings but only fires on macOS; `Super`
is rejected on other platforms at config load. On layouts where AltGr reports as
Ctrl+Alt, a press that produces text is treated as text input, so AltGr chords
do not fire the Ctrl+Alt defaults.

The core split/tab/workspace actions have headless event and real-PTY tests;
actual native modifier handling and window controls still require local testing.
Closing a whole workspace requires confirmation, including when its final terminal
is closed. Cancel/Esc keeps all sessions running; Cancel is focused initially.
Closing an ordinary terminal or pane remains immediate. Switching never closes sessions.

## System status footer

A thin colored footer shows system CPU/GPU/RAM/disk-capacity meters and sparklines,
with compact display on narrow windows. The left half is metrics; the right half
shows battery/power, interface traffic, connection type, local IP and region/date/time. Public IP is hidden when unavailable;
OS region is not physical location. GPU statistics depend on driver support; missing
counters show — rather than 0%. Sampling is shared across windows and runs outside
the UI thread. macOS reads Mach/VM/IOKit counters. Linux reads /proc/stat,
/proc/meminfo, statvfs and sysfs power/net counters without commands or privileges;
GPU utilization covers amdgpu (sysfs) and NVIDIA (NVML via dlopen) — Intel has no
unprivileged counter and honestly shows —. [Details](docs/STATUS_BAR.md).

## Configuration and state

On macOS, use the native OS menu bar: **Kiterm → Settings…** opens graphical
settings with theme/font selectors, previews, UI/behavior controls and shortcut editing; **Kiterm → Reload Configuration** applies the saved file.
These mouse actions target the focused Kiterm window and preserve winit's standard
About/Services/Hide/Quit entries. Existing configurable shortcuts are unchanged.
Appearance also offers terminal background opacity (0–100%); text and controls
remain solid. The global native menu extension is macOS-only for now. See [all settings](docs/SETTINGS.md)
for presets, custom theme files, validation, limits and staged Save/Cancel behavior.

macOS files:

```
~/.config/kiterm/config.toml
~/Library/Application Support/Kiterm/state.json
```

Kiterm creates its starter configuration on first launch; no manual setup is
needed. Explicit TOML fields override saved preferences; omitted fields retain
them (including font size and sidebar visibility). Cmd+Shift+, reloads TOML/fonts.
⌘0 resets to the font size at application launch. Existing legacy macOS config is
copied into the new directory without deleting the original. XDG_CONFIG_HOME and
KITERM_CONFIG_DIR are supported. See [config.example.toml](config.example.toml).

Your normal Oh My Zsh / Powerlevel10k configuration is loaded without editing your
dotfiles. IosevkaTerm NF is preferred; an embedded Nerd Font supplies missing
icons even on clean machines. Kiterm-only additions and a portable prompt preset
live beside config.toml. New users can opt into the same shell libraries with
`sh ~/.config/kiterm/setup-shell.sh` after first launch. Details and limitations:
[shell configuration](docs/SHELL_CONFIGURATION.md).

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
# macOS: exercise actual AppKit menus/callbacks on the process main thread
KITERM_TEST_NATIVE_MENU=1 cargo test -p kiterm-platform --test native_menu
# Real PTY tests: shell, session independence, resize, vim, macOS top
cargo test -p kiterm-terminal --test pty -- --ignored --test-threads=1
```

The app integration tests execute real `/bin/sh` PTYs by default. The additional
PTY/Vim/top suite is opt-in because it runs local login-shell startup scripts and
interactive programs. Do not run these tests as root.
Follow the [manual acceptance checklist](docs/VALIDATION.md) as well: headless
PTY tests cannot prove native input or GPU rendering works.

## Desktop installation

macOS — an `.app` bundle next to the build tree, openable/launch-at-login like any app:

```sh
./scripts/bundle-macos.sh
open target/Kiterm.app
```

The script builds release, assembles a local bundle and ad-hoc signs it. It does
not require the App Store, a paid developer account, or notarization.

Linux — install the binary plus a menu entry (XDG), then start Kiterm from the
applications menu, panel/dock favorites or by typing `kiterm` in any shell —
never again through cargo:

```sh
./scripts/install-linux.sh          # user install: ~/.local/bin + ~/.local/share
./scripts/install-linux.sh --system # or /usr/local via sudo
```

The script builds release, installs `kiterm` into `$PATH`, drops
`kiterm.desktop` and a hicolor PNG icon set (generated from the centered
1024 master, so it never depends on font rendering; `StartupWMClass=kiterm-app`)
into the applications dir and refreshes the desktop/icon caches. Re-run it after
every code change to update the installed copy.

## Scope and limitations

- Extra native windows have independent state files but are not automatically
  reopened on next launch. Root state/split restoration is tested.
- Cmd+W closes one terminal; Ctrl+D / pane × closes all terminals in a pane.
  Removing the final pane with Ctrl+D is refused.
- No terminal mouse-reporting protocol, images, advanced keyboard
  protocols, ligatures or accessibility-specific terminal navigation.
- Basic cell text/color/cursor rendering with configurable cursor shape/blinking;
  no bold/italic face selection. Unicode width/combining state comes from Alacritty; visible glyphs
  use an embedded Nerd Font fallback. Other glyphs depend on installed fonts;
  complex-script cell shaping is not verified.
- macOS and Linux are supported targets with platform-specific default shortcut
  tables (see above). The full headless suite (event dispatch, real PTYs) runs on
  both; live X11/Wayland window behavior, hardware layouts and clipboard remain
  manual checks. Live working-directory lookup works on macOS (`proc_pidinfo`)
  and Linux (`/proc/<pid>/cwd`); denied/unsupported lookups retain the
  last-known terminal directory.
- OSC 52 remote clipboard access is intentionally disabled.
- No process or terminal-buffer restoration across restarts, no external config-file watcher (explicit reload is supported),
  no multi-instance state locking, no crash recovery beyond last atomic save.
- Session creation failures appear in the pane; fix the directory/shell and
  restart, or close that tab and create another. Shell exit leaves output visible.
- Busy inactive sessions can request redraws; damage-based partial GPU updates are
  not implemented. Live directory headers poll once per second while the app is open.

[Architecture and dependencies](docs/ARCHITECTURE.md)

## Everyday terminal interactions

- Double-click selects a word; triple-click selects a logical line, including
  soft-wrapped lines. Selection also works in retained scrollback.
- Cmd-click (macOS) / Ctrl-click (Linux) opens HTTP(S) links in the default browser.
  Printed URLs and OSC 8 web links are supported; non-web URI schemes are rejected.
- Drop one or more files/directories onto a pane to insert quoted POSIX-shell
  paths there, without executing the command or pressing Enter. Spaces, quotes,
  accents and shell metacharacters are preserved. Control-character or non-UTF-8
  paths are rejected rather than inserted unsafely. This quoting targets sh/zsh/
  bash-compatible command lines; it does not change remote file accessibility.
- Terminal input enables native composition at the cursor. Preedit text stays
  local until committed; accents and decomposed combining marks retain their
  UTF-8 bytes. A small embedded combining-mark fallback keeps supported accents
  available without changing the configured font. No emoji work or complex-script
  shaping is included.

Automated tests cover native-style events through real PTYs, selection, browser
requests (without launching a browser), safe shell argument roundtrips and accent
rendering geometry. Hardware keyboard layouts, Finder/browser integration and
Linux X11/Wayland behavior still need native manual verification.

## AI usage panel

**Cmd+J** toggles the global, resizable local AI usage dashboard above the footer:
tool/model token metrics, usage shares, daily bars and a yearly contribution
heatmap. Collection runs in the background without credentials or network calls.
Supported histories and explicit quota/Cursor/Copilot limitations are documented
in [AI_USAGE.md](docs/AI_USAGE.md). If you maintain a custom shortcut list, add
Cmd+J → toggle_ai_usage in Settings → Shortcuts (or TOML) and save/reload;
Kiterm deliberately does not overwrite your custom bindings.
