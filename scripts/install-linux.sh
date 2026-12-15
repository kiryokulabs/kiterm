#!/bin/sh
# Install Kiterm into the desktop menus, the macOS-bundle counterpart for Linux.
# User install (default): ~/.local/bin/kiterm + ~/.local/share/{applications,icons}
# System install: ./scripts/install-linux.sh --system   (uses sudo for /usr/local)
set -eu
[ "$(uname -s)" = Linux ] || { echo "Linux is required" >&2; exit 1; }
cd "$(dirname "$0")/.."

system=0
[ "${1:-}" = "--system" ] && system=1
[ $# -eq 0 ] || [ $# -eq 1 ] || { echo "usage: $0 [--system]" >&2; exit 2; }

cargo build --release -p kiterm-app
if [ "$system" = 1 ]; then
    bin=/usr/local/bin/kiterm
    apps=/usr/local/share/applications/kiterm.desktop
    icons=/usr/local/share/icons/hicolor
    run() { sudo "$@"; }
else
    prefix=${XDG_PREFIX:-"$HOME/.local"}
    bin=$prefix/bin/kiterm
    apps=$prefix/share/applications/kiterm.desktop
    icons=$prefix/share/icons/hicolor
    run() { "$@"; }
fi

run install -Dm755 target/release/kiterm-app "$bin"
# hicolor size set generated from the centered 1024 master (scripts must not
# depend on font rendering: kiterm.svg's <text> shifts with fallback fonts).
rm -f "$icons/scalable/apps/kiterm.svg"
rm -f "$icons/1024x1024/apps/kiterm.png"
for dir in assets/icon/hicolor/*/apps; do
    size=$(basename "$(dirname "$dir")")
    run install -Dm644 "$dir/kiterm.png" "$icons/$size/apps/kiterm.png"
done

tmp=$(mktemp)
cat >"$tmp" <<'DESKTOP'
[Desktop Entry]
Type=Application
Name=Kiterm
GenericName=Terminal
Comment=Workspace-oriented terminal emulator
Exec=kiterm
Icon=kiterm
Terminal=false
Categories=System;Utility;TerminalEmulator;
StartupNotify=true
# winit reports this WM_CLASS; without it launched instances float ungrouped.
StartupWMClass=kiterm-app
DESKTOP
run install -Dm644 "$tmp" "$apps"
rm -f "$tmp"

command -v update-desktop-database >/dev/null && run update-desktop-database "$(dirname "$apps")" || true
command -v gtk-update-icon-cache >/dev/null && run gtk-update-icon-cache -q "$icons" || true

echo "Installed: $bin"
echo "Menu entry: $(basename "$apps")"
echo "Start from the desktop menu or by running 'kiterm' anywhere in PATH."
