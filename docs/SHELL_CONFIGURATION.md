# Shell appearance and portable preferences

Kiterm starts a real interactive login Zsh. Oh My Zsh and Powerlevel10k are shell
configuration, not plugins in the terminal renderer. The inspected user setup
already loaded both successfully; Kiterm's previous Menlo font lacked the Nerd
Font icons used by the prompt. The renderer now includes Hack Nerd Font Mono as
an embedded fallback. It prefers the configured installed font, understands
IosevkaTerm NF's family alias, and never requires users to install a font globally.

## Files

On first launch Kiterm creates:

```
~/.config/kiterm/
  config.toml        # application preferences, graphical Settings + Advanced TOML
  zshrc              # editable Kiterm-only shell additions
  p10k.zsh           # portable two-line, Kanagawa-inspired prompt preset
  setup-shell.sh     # optional Oh My Zsh/Powerlevel10k installer
  themes/            # custom TOML themes; see SETTINGS.md
  zsh/               # startup forwarding files; leave these managed files alone
```

`KITERM_CONFIG_DIR` overrides the directory; otherwise `$XDG_CONFIG_HOME/kiterm`
is used when XDG_CONFIG_HOME is absolute, or `~/.config/kiterm`. State remains in
`~/Library/Application Support/Kiterm/state.json` on macOS. An old explicit
`~/Library/Application Support/Kiterm/config.toml` is copied verbatim if no new
config exists; the original is not removed. Invalid settings stop startup rather
than being replaced. Existing editable configuration files are never overwritten.

Explicit TOML fields override saved preferences. Omitted fields retain saved
preferences or defaults, including font-size and sidebar changes made in the UI.
The initial config only fixes the font family; it does not freeze runtime settings
or the default keybinding list. The previous implicit Menlo default becomes
IosevkaTerm NF; explicit TOML font choices and other saved font families are kept.
Missing installed fonts fall back to the embedded Nerd Font. The portable preset
resembles the user's lean prompt, not a copy of their complete private setup.

## Existing Zsh users

No changes to `~/.zshrc`, `~/.p10k.zsh`, plugins, aliases, PATHs or other terminals
are necessary. Kiterm forwards `.zshenv`, `.zprofile`, `.zshrc`, `.zlogin` once,
respecting a custom ZDOTDIR and changes made to it in personal startup files.
It restores the user's ZDOTDIR before normal shell use, nested Zsh and logout.
Kiterm's `zshrc` runs after personal `.zshrc`; an already loaded Powerlevel10k
prompt remains unchanged. Only Zsh gets this startup integration; other shells
continue using their own normal startup behavior.

To use the independent Kiterm prompt preset instead of your existing personal
preset, uncomment the final `source` line in `~/.config/kiterm/zshrc`. Edit
`~/.config/kiterm/p10k.zsh` for prompt changes. Keep personal machine paths and
secrets outside repository presets. New shell settings apply to new terminals;
Cmd+Shift+, reloads application TOML/fonts, not existing shell processes.

## New users / standalone app downloads

The executable embeds the font, starter configuration, prompt preset and installer,
so they are available without the source checkout. Zsh itself is required; macOS
provides it. Installing the optional shell libraries is a deliberate opt-in:

```sh
# First launch Kiterm to create its configuration, then:
sh ~/.config/kiterm/setup-shell.sh
# Or from a source checkout:
sh scripts/setup-shell.sh
```

The installer needs git and internet access. It clones the official Oh My Zsh and
Powerlevel10k repositories under `~/.config/kiterm/shell/`; it does not modify
personal dotfiles, use sudo, run the Oh My Zsh home-directory installer, or update
existing checkouts. Open a new Kiterm terminal afterward. Gitstatus may perform
its upstream first-use binary setup; offline systems can disable it in Kiterm's
zshrc with `POWERLEVEL9K_DISABLE_GITSTATUS=true`. There are no automatic downloads
by the Kiterm application itself. Other shells and configurations remain usable
without either library. Existing Oh My Zsh/Powerlevel10k installations are reused.
For custom configuration directories, set KITERM_CONFIG_DIR when running the
installer too. Library installation wasn't executed in the restricted test
network; startup was tested using fixture libraries and the actual installed stack.

## Validation

- Tests cover first-run settings, preserving runtime preferences, migration without
  deletion, invalid old config, no overwrites, startup order, custom ZDOTDIR,
  normal logout, isolated shell overrides, portable/personal prompt selection,
  and actual embedded icon coverage without installed fonts.
- Real-PTY opt-in tests check the user's installed Oh My Zsh/Powerlevel10k,
  Nerd Font codepoints, shell input/resizing/independent sessions and interactive Vim.
- Native visual appearance still requires a local desktop check.

References: [Zsh startup files](https://zsh.sourceforge.io/Doc/Release/Files.html),
[Powerlevel10k fonts/setup](https://github.com/romkatv/powerlevel10k),
[Oh My Zsh](https://github.com/ohmyzsh/ohmyzsh).

Graphical appearance/font/interface/behavior settings: [SETTINGS.md](SETTINGS.md).
