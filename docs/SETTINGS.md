# Graphical settings

Open **Kiterm → Settings…** in the macOS system menu, or use the configured
OpenSettings shortcut (Cmd+, on macOS, Ctrl+Shift+, on Linux by default). All
sections operate on a staged draft.
**Save and apply** validates, atomically replaces `~/.config/kiterm/config.toml`,
and updates every open window without restarting PTYs. **Cancel** discards unsaved
changes; **Reset defaults** stages defaults, it does not save immediately.
Escape cancels the topmost modal (including Settings), discarding its unsaved
changes. New/rename/description and workspace-close confirmation also support
Escape. With no modal open, Escape continues to reach the focused terminal.
Errors stay in the settings window. Duplicate/invalid shortcuts disable saving.
A successful save uses the existing three-second notification toast.

## Presentation

Settings uses a vertical category navigator with small monochrome vector icons
(sun, text, panel, sliders, keyboard and code), aligned two-column forms and a
scrollable content area (including the preview). Save/Cancel stay outside the
scroll area, with the primary save action on the right. Controls share 30px
heights, restrained 3px corners and consistent 13px proportional text; titles/
headings are 16px and supporting notes 11px. The configured proportional UI font family is
retained; terminal preview typography still reflects terminal font/spacing.
The scoped dialog style does not change terminal, pane-header or sidebar sizes.
Settings cannot collapse: no collapse arrow or title-bar double-click toggling,
and previously collapsed state is reopened automatically. Workspace name dialogs
use matching compact type, padding, 30px inputs and a right-aligned primary action;
their action row is content-sized rather than consuming unused height. Autofocus,
Enter to submit and Escape to cancel retain their existing semantics.
Errors/warnings use the theme's semantic colors. Small desktop windows constrain
the dialog size rather than allowing actions to fall below the viewport.

The workspace sidebar no longer shows a redundant WORKSPACES heading. It uses
padded full-width rows, a subtle active accent/hover state and a narrow active
marker instead of circle glyphs. Long names ellipsize on one line; full details,
creation/toggle controls, selection and workspace context menus are retained.
Workspace names use a real bold UI face and a size two points below the sidebar
base size (minimum 8px; defaults to 12px). Compact rows use 12px vertical allowance,
comfortable rows 16px. Header controls are left-aligned vector icons matching
pane controls, with no extra top padding and centers aligned to pane headers. Drag workspace rows above/below another row to reorder; the accent
line marks insertion. Order is saved in workspace state and restored on restart,
without changing active workspace IDs or running terminal sessions.
Holding the configured workspace-selection modifiers reveals numeric shortcut
hints on the right of workspace rows (Cmd by default; Option/custom combinations
are respected), including when collapsed. Release or focus loss removes them. Hints
come from the actual dispatcher; 1–8 select positional workspaces and 9 targets
the last workspace. Custom numeric remaps display their actual keys.
The collapsed sidebar is a 44px icon rail: each workspace has a minimal stacked-
windows vector icon, an active marker and a clickable row. Hover shows its name,
directory and configured shortcuts. Modifier-held numbers appear beside icons.
The list scrolls with the wheel/trackpad; the toggle uses the same vector drawing
as the expanded header. Expanding restores the saved sidebar width and names.

## Appearance

Included choices: Kiterm Dark, Kiterm Light, Midnight (retained for compatibility),
Kanagawa, Catppuccin Mocha and Follow system. Follow system reacts to winit/egui
system-theme changes without restarting. Themes supply actual terminal defaults,
ANSI 0–15, selection/cursor and sidebar/header/divider/active-state colors, not
just the window background. Indexed colors 16–255 keep the standard xterm cube.
Application-provided truecolors and OSC color overrides remain intact.

Color pickers expose the terminal palette and interface colors. Overrides are
stored in `[colors]`; **Reset color overrides** returns to the selected theme.
Overrides take priority over presets, including Follow system. Selecting another
preset clears overrides. In TOML, explicitly choosing a theme without a colors
table also clears old saved overrides.

Powerlevel10k is independent: its segments/prompt and explicit truecolors come
from Zsh, not Kiterm. A dark Powerlevel10k prompt may retain its own colors even
when a light terminal theme is selected.

### Custom themes

First launch creates `~/.config/kiterm/themes/example.toml`. Copy it to a new
filename and edit hex colors, then use **Refresh custom themes** and select the
file in Appearance. A theme file uses the following root-level keys (not a
`[colors]` wrapper; the example includes all keys):

```toml
dark = true
background = "#1f1f28"
foreground = "#dcd7ba"
selection_background = "#2d4f67"
selection_foreground = "#dcd7ba"
cursor = "#c8c093"
sidebar = "#1f1f28"
header = "#1f1f28"
active_header = "#2a2a37"
divider = "#54546d"
accent = "#7e9cd8"
muted = "#727169"
ansi = ["#090618", "#c34043", "#76946a", "#c0a36e",
        "#7e9cd8", "#957fb8", "#6a9589", "#c8c093",
        "#727169", "#e82424", "#98bb6c", "#e6c384",
        "#7fb4ca", "#938aa9", "#7aa89f", "#dcd7ba"]
```

Missing custom-theme keys use Kiterm Dark defaults; invalid keys/colors fail
validation. Filenames must stay within `themes/`. Config selects the file with
`theme = "custom"` and `custom_theme = "my-theme.toml"`. Explicit reload re-reads
it; there is no external-file watcher. Deleted/bad themes do not prevent opening
Settings to select a replacement; a bad theme cannot overwrite active settings.

### Terminal opacity

Appearance → **Terminal background opacity** ranges from 0% (transparent) to 100%
(opaque). The default is 100%, preserving existing configurations. For example:

```toml
background_opacity = 0.85
```

The checkerboard preview represents the desktop behind the terminal. Changes are
staged until Save and apply; Cancel keeps the current opacity. Opacity is separate
from theme choice and updates every existing window without restarting sessions.
Native windows request compositor transparency at creation and the GPU clears to
zero alpha. One default-background layer covers the terminal content/padding;
normal cells do not repaint it and accidentally restore full opacity.

This setting affects the **default terminal background**, not text, cursor,
selection, sidebar, headers, settings or native window decorations. Non-default
application backgrounds (for example, a Vim or Powerlevel10k color different from
the terminal default) remain opaque. No blur/vibrancy is added. Actual desktop
transparency requires a capable GPU/window-system compositor; unsupported wgpu
surfaces log a warning and may remain opaque. Linux compositor behavior and native
visual appearance still require local verification.

## Fonts

Searchable selectors list installed font families plus the embedded Hack Nerd
Font Mono. Terminal family/size and extra line/character spacing have a preview
rendered by the same cell painter, including accented text, Nerd Font icons,
selection and cursor. UI family and base size are independent; empty
`ui_font_family` uses egui's default UI font, not an assumed native system font.
UI-font changes take effect when saved. No ligatures or new complex shaping.
Use monospaced fonts for predictable terminal-cell alignment.

The terminal's configured font remains first, then the embedded Nerd Font supplies
missing glyphs. Font lists are enumerated when opening Settings, not every frame;
reopen after installing a font. Spacing is additional nonnegative logical pixels,
shared by rendering, mouse-selection geometry and PTY-grid resizing.

## Interface

- Sidebar visibility, width and text size. Existing mouse width resizing remains.
- Header text size, compact/comfortable density and full/home-abbreviated paths.
- Terminal padding and divider thickness, with geometry/minimum-size updates.
- Focus remains header-only; no terminal focus border was reintroduced.

## Behavior and shortcuts

Shortcut tooltips and action hints use the active user keybindings, not fixed
default labels. Multiple bindings are listed; unbound actions show no shortcut.
They update after Save and apply or configuration reload. Manual TOML edits must
be reloaded (or Kiterm restarted), matching the shortcut dispatcher's behavior.

- Default block/beam/underline cursor and optional blinking. Applications can
  still request their own cursor shape. Blink schedules repaint even when idle.
- Scrollback limit (0–1,000,000 lines), updated in existing emulators. Reducing the
  limit irreversibly drops oldest lines; it does not restart shells.
- Scroll speed (fractional wheel input accumulates per terminal) and keyboard
  divider-resize step in logical pixels.
- Default shell and working directory. Save checks both exist; new sessions use
  the shell. Existing workspace/session directory inheritance is unchanged.
- Workspace-close confirmation toggle, enabled by default. Disabling it closes
  workspace processes without asking. Pane/tab/window behavior is unchanged.
- Quit confirmation toggle, enabled by default (TOML: confirm_quit = true).
  Cmd+Q (or its configured replacement) and the macOS application menu Quit show
  a confirmation before terminating sessions in all windows. Cancel or Escape
  keeps sessions running. Disabling it restores immediate application quit.
  Closing windows, Dock/system termination and force-quit are separate OS paths;
  this option guards the application Quit action, not those paths.
- Shortcut editor: add/remove entries, select actions, reset defaults and detect
  duplicate combinations through the same central Dispatcher as terminal input.
  Only saved bindings take effect; shell controls and unowned input are unchanged.

Advanced TOML remains available. Switching away validates edits into the draft;
invalid edits stay visible instead of being discarded. Choosing Save writes the
complete effective preferences (comments are not retained by the form editor).
Explicit file fields win on restart; omitted fields retain saved preferences.
Runtime font zoom/width changes do not rewrite explicit TOML values automatically.
Legacy flat keys/theme names and version-2 JSON states remain readable; new fields
have defaults. Configuration/data path overrides still work for isolated tests.

## Validation

Automated tests cover real GUI clicks through sections/theme/font search/cancel
and Save, atomic config roundtrips/errors, theme palettes and scoped custom files,
system appearance changes, conflicts, independent UI/terminal fonts, spacing,
actual emulator colors/history/cursors, cross-window updates and live PTY IDs.
Native-menu callbacks and shell/Vim/Powerlevel10k PTY checks are separate opt-ins.
A native desktop visual review is still required; no Linux execution is claimed.

## Terminal headers and find

While a foreground OpenSSH client runs, its terminal header shows the destination
(e.g. `root@192.0.2.1`) instead of the local directory. Returning to the local shell
restores its path. This uses process arguments on macOS/Linux, not prompt escape
sequences or credential files. `ssh -l user host` is also supported. An SSH config
alias is shown as entered; Kiterm does not resolve its user/host configuration.
Wrappers, nested SSH and remote sessions inside tmux are not automatically
identified. Remote identity is transient and never replaces the local working
directory used for new shells or persisted state.

**Cmd+F** opens a small find bar at the top-right of the focused pane. Search is
literal, case-insensitive, includes that terminal's retained scrollback and
highlights/scrolls to a match. **Enter/Shift+Enter** (or arrow buttons) navigate
forward/backward, wrapping at the ends. **Esc** or × closes the bar. Clicking
outside the bar returns typing to the terminal; Cmd+F refocuses the field.
Searches are independent per terminal and are not persisted across restarts.

The default shortcut is configurable as action `find` in Settings → Shortcuts.
Exact previous default lists are upgraded automatically; explicit custom lists
are preserved. If you have a custom list, add this entry to it (do not replace
your other bindings):

```toml
[[keybindings]]
shortcut = "Cmd+F"
action = "find"
```

## Terminal scrollbar

Settings → Interface → **Show terminal scrollbar while scrolling** controls a
3-pixel overlay in each terminal (enabled by default). It appears when scrolling
or navigating through history, stays while hovered/dragged, and otherwise fades
out after about 1.3 seconds. Drag the thumb or click the track to move through
actual scrollback. No terminal columns are reserved and PTY dimensions do not
change. It stays hidden with no history and in alternate-screen apps such as Vim.

TOML: `scrollbar_visible = false` disables it. Save and apply (or reload after a
manual TOML edit) updates existing panes without restarting shells. Existing
TOML/JSON files without this field use the enabled default; no schema migration
or history changes are required. No ongoing animation is scheduled once hidden.
