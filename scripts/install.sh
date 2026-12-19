#!/bin/sh
# Install published binaries. No Rust toolchain or security-setting changes.
set -eu

fail() { printf 'Error: %s\n' "$*" >&2; exit 1; }
case "${1:-}" in
    --help|-h)
        echo 'Usage: sh install.sh'
        echo 'Installs the latest stable release from kiryokulabs/kiterm.'
        echo 'macOS Apple Silicon: ~/Applications/Kiterm.app (no sudo).'
        echo 'Linux x86_64 Debian/Ubuntu: system package via APT (may need sudo).'
        exit 0;;
esac
[ "$#" -eq 0 ] || fail 'Unexpected arguments. Use --help for usage.'

os=$(uname -s)
arch=$(uname -m)
# Rosetta reports x86_64 even though the Mac can run the native arm64 release.
if [ "$os/$arch" = Darwin/x86_64 ] &&
    [ "$(sysctl -in sysctl.proc_translated 2>/dev/null || true)" = 1 ]; then
    arch=arm64
fi
case "$os/$arch" in
    Darwin/arm64) tools='curl shasum hdiutil ditto codesign';;
    Linux/x86_64)
        command -v apt-get >/dev/null 2>&1 ||
            fail 'This installer requires Debian/Ubuntu with APT. See GitHub Releases for manual Linux installation.'
        tools='curl sha256sum apt-get id chmod'
        if [ "$(id -u)" != 0 ]; then tools="$tools sudo"; fi;;
    *) fail "Unsupported platform: $os/$arch. Supported: macOS arm64, Debian/Ubuntu Linux x86_64.";;
esac
for tool in $tools; do
    command -v "$tool" >/dev/null 2>&1 || fail "Required tool not found: $tool"
done

work=$(mktemp -d "${TMPDIR:-/tmp}/kiterm-install.XXXXXX")
mounted=0
app_stage=''
cleanup() {
    if [ "$mounted" = 1 ]; then hdiutil detach "$work/mount" -quiet >/dev/null 2>&1 || true; fi
    if [ -n "$app_stage" ]; then
        if [ -e "$app_stage/previous.app" ] || [ -L "$app_stage/previous.app" ]; then
            if [ ! -e "$destination" ] && [ ! -L "$destination" ]; then
                if ! mv "$app_stage/previous.app" "$destination"; then
                    printf 'Previous app preserved at: %s/previous.app\n' "$app_stage" >&2
                    app_stage=''
                fi
            fi
        fi
        if [ -n "$app_stage" ]; then rm -rf "$app_stage"; fi
    fi
    rm -rf "$work"
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' HUP TERM

repo=https://github.com/kiryokulabs/kiterm
printf 'Finding the latest Kiterm release...\n'
release=$(curl --proto '=https' --proto-redir '=https' -fsSL --retry 3 \
    -o /dev/null -w '%{url_effective}' "$repo/releases/latest")
case "$release" in
    "$repo/releases/tag/"*) tag=${release##*/};;
    *) fail 'Unable to resolve the latest GitHub release.';;
esac
case "$tag" in ''|*[!0-9A-Za-z.+-]*) fail 'Invalid release tag.';; esac
version=${tag#v}
case "$version" in [0-9]*.[0-9]*.[0-9]*) ;; *) fail 'Invalid release version.';; esac
if [ "$os" = Darwin ]; then
    asset="Kiterm-$version-macos-arm64.dmg"
else
    asset="kiterm-$version-linux-amd64.deb"
fi
url="$repo/releases/download/$tag/$asset"
printf 'Downloading Kiterm %s for %s/%s...\n' "$version" "$os" "$arch"
curl --proto '=https' --proto-redir '=https' -fsSL --retry 3 "$url" -o "$work/$asset"
curl --proto '=https' --proto-redir '=https' -fsSL --retry 3 "$url.sha256" -o "$work/checksum"
# Compare only the hash; never execute paths supplied by the checksum file.
expected=$(awk 'NR == 1 { print $1 }' "$work/checksum")
[ "${#expected}" -eq 64 ] || fail 'Invalid SHA256 checksum.'
case "$expected" in *[!0-9a-f]*) fail 'Invalid SHA256 checksum.';; esac
if [ "$os" = Darwin ]; then
    actual=$(shasum -a 256 "$work/$asset")
else
    actual=$(sha256sum "$work/$asset")
fi
actual=${actual%% *}
[ "$actual" = "$expected" ] || fail 'SHA256 mismatch. Nothing was installed.'
printf 'SHA256 verified.\n'

if [ "$os" = Darwin ]; then
    printf 'Quit Kiterm before replacing an existing installation.\n'
    mkdir "$work/mount"
    hdiutil attach "$work/$asset" -readonly -nobrowse -mountpoint "$work/mount" -quiet >/dev/null 2>&1 ||
        fail 'Unable to mount the verified disk image.'
    mounted=1
    source_app="$work/mount/Kiterm.app"
    [ -x "$source_app/Contents/MacOS/kiterm" ] || fail 'The disk image does not contain Kiterm.app.'
    codesign --verify --deep --strict "$source_app" >/dev/null 2>&1 || fail 'App signature verification failed.'
    mkdir -p "$HOME/Applications"
    app_stage=$(mktemp -d "$HOME/Applications/.kiterm-install.XXXXXX")
    ditto "$source_app" "$app_stage/Kiterm.app"
    destination="$HOME/Applications/Kiterm.app"
    # Keep a recoverable copy until the replacement succeeds.
    if [ -e "$destination" ] || [ -L "$destination" ]; then
        mv "$destination" "$app_stage/previous.app"
    fi
    if ! mv "$app_stage/Kiterm.app" "$destination"; then
        if [ -e "$app_stage/previous.app" ] || [ -L "$app_stage/previous.app" ]; then
            if ! mv "$app_stage/previous.app" "$destination"; then
                backup="$app_stage/previous.app"
                app_stage=''
                fail "Restore failed. Your previous app is preserved at: $backup"
            fi
        fi
        fail 'Unable to install Kiterm.app.'
    fi
    printf 'Installed: %s\n' "$destination"
    printf 'Open it from Finder. An existing /Applications/Kiterm.app was not changed.\n'
    printf 'This release is not notarized. macOS may require approval in System Settings > Privacy & Security.\n'
else
    # Let APT install declared runtime dependencies; do not assume a static binary.
    chmod 755 "$work"
    chmod 644 "$work/$asset"
    printf 'Installing the system package and its dependencies with APT...\n'
    if [ "$(id -u)" = 0 ]; then
        apt-get install -y "$work/$asset"
    else
        sudo apt-get install -y "$work/$asset"
    fi
    printf 'Installed. Open Kiterm from your application menu or run kiterm.\n'
fi
printf 'Your Kiterm configuration and saved workspaces were not changed by this installer.\n'
