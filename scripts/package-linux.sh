#!/bin/sh
# Native Debian/Ubuntu x86_64 builder. No root privileges or installation needed.
set -eu
[ "$(uname -s)" = Linux ] && [ "$(uname -m)" = x86_64 ] || {
    echo "Packaging requires Linux x86_64 (Debian/Ubuntu)." >&2; exit 1;
}
for tool in cargo file dpkg-deb dpkg-shlibdeps desktop-file-validate sha256sum; do
    command -v "$tool" >/dev/null || { echo "Missing packaging tool: $tool" >&2; exit 1; }
done
cd "$(dirname "$0")/.."
cargo build --release --locked -p kiterm-app
file -b target/release/kiterm-app | grep -q 'ELF 64-bit.*x86-64' || {
    echo "Expected a Linux x86_64 ELF executable." >&2; exit 1;
}
package_id=$(cargo pkgid -p kiterm-app)
version=${package_id##*@}
# Debian sorts prereleases before their eventual stable release.
deb_version=$(printf '%s' "$version" | sed 's/-/~/')
out="$PWD/target/packages"
mkdir -p "$out"
work=$(mktemp -d "${TMPDIR:-/tmp}/kiterm-linux.XXXXXX")
trap 'rm -rf "$work"' EXIT HUP INT TERM
root="$work/debian/kiterm"
mkdir -p "$root/DEBIAN" "$root/usr/bin" "$root/usr/share/applications" \
    "$root/usr/share/doc/kiterm" "$root/usr/share/icons"
install -m 755 target/release/kiterm-app "$root/usr/bin/kiterm"
cp -R assets/icon/hicolor "$root/usr/share/icons/hicolor"
cp assets/fonts/LICENSE-*.txt "$root/usr/share/doc/kiterm/"
cp LICENSE TRADEMARKS.md "$root/usr/share/doc/kiterm/"
cp config.example.toml "$root/usr/share/doc/kiterm/"
cat > "$root/usr/share/applications/kiterm.desktop" <<'DESKTOP'
[Desktop Entry]
Type=Application
Name=Kiterm
GenericName=Terminal
Comment=Workspace-oriented terminal emulator
Exec=/usr/bin/kiterm
Icon=kiterm
Terminal=false
Categories=System;Utility;TerminalEmulator;
StartupNotify=true
StartupWMClass=kiterm-app
DESKTOP
desktop-file-validate "$root/usr/share/applications/kiterm.desktop"
cat > "$work/debian/control" <<'CONTROL'
Source: kiterm
Section: utils
Priority: optional
Maintainer: Kiryoku Labs <noreply@github.com>

Package: kiterm
Architecture: amd64
Description: Workspace-oriented native terminal emulator
CONTROL
binary="$root/usr/bin/kiterm"
linked=$(cd "$work" && dpkg-shlibdeps -O -e"$binary")
linked=${linked#shlibs:Depends=}
[ -n "$linked" ] || { echo "Unable to determine shared-library dependencies." >&2; exit 1; }
# winit/wgpu also dlopen windowing and GPU libraries, invisible to shlibdeps.
cat > "$root/DEBIAN/control" <<CONTROL
Package: kiterm
Version: $deb_version
Architecture: amd64
Section: utils
Priority: optional
Maintainer: Kiryoku Labs <noreply@github.com>
Homepage: https://github.com/kiryokulabs/kiterm
Installed-Size: $(du -sk "$root/usr" | cut -f1)
Depends: $linked, libx11-6, libxcursor1, libxi6, libxrandr2, libxkbcommon0, libxkbcommon-x11-0, libwayland-client0, libegl1, libgl1
Recommends: mesa-vulkan-drivers | vulkan-icd
Description: Workspace-oriented native terminal emulator
 Native Rust terminal with independent workspaces, panes and terminal sessions.
CONTROL
deb="kiterm-${version}-linux-amd64.deb"
dpkg-deb --build --root-owner-group "$root" "$work/$deb"
dpkg-deb --info "$work/$deb"
mv "$work/$deb" "$out/$deb"
name="kiterm-${version}-linux-x86_64"
mkdir -p "$work/$name/licenses"
cp "$root/usr/bin/kiterm" "$work/$name/kiterm"
cp assets/fonts/LICENSE-*.txt "$work/$name/licenses/"
cp LICENSE TRADEMARKS.md "$work/$name/licenses/"
cp config.example.toml "$work/$name/"
cat > "$work/$name/README.txt" <<'NOTICE'
Kiterm for Linux x86_64 (glibc), not a static or universally portable build.
Run ./kiterm from a graphical desktop session. Rust is not needed to run it.
Use the .deb on Debian/Ubuntu to install desktop integration and dependencies.
This archive does not bundle system libraries or GPU drivers.
Configuration is created at $XDG_CONFIG_HOME/kiterm (default ~/.config/kiterm).
NOTICE
tar -czf "$out/$name.tar.gz" -C "$work" "$name"
(cd "$out" && sha256sum "$deb" > "$deb.sha256" && sha256sum "$name.tar.gz" > "$name.tar.gz.sha256")
printf 'Created packages in %s\n' "$out"
