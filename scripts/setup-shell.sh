#!/bin/sh
# Explicit opt-in. Never modifies ~/.zshrc or installs system-wide software.
set -eu
config=${KITERM_CONFIG_DIR:-${XDG_CONFIG_HOME:-$HOME/.config}/kiterm}
command -v git >/dev/null || { echo 'Install git first.' >&2; exit 1; }
command -v zsh >/dev/null || { echo 'Install zsh and select it in Kiterm settings first.' >&2; exit 1; }
mkdir -p "$config/shell"
if [ ! -r "$config/shell/oh-my-zsh/oh-my-zsh.sh" ]; then
  git clone --depth=1 https://github.com/ohmyzsh/ohmyzsh.git "$config/shell/oh-my-zsh"
fi
if [ ! -r "$config/shell/powerlevel10k/powerlevel10k.zsh-theme" ]; then
  git clone --depth=1 https://github.com/romkatv/powerlevel10k.git "$config/shell/powerlevel10k"
fi
printf 'Installed optional shell libraries in %s/shell. Open a new Kiterm terminal.\n' "$config"
