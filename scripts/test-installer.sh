#!/bin/sh
# Contract tests with mocked downloads, OS tools and installation. No network/root.
set -eu
cd "$(dirname "$0")/.."
installer="$PWD/scripts/install.sh"
work=$(mktemp -d "${TMPDIR:-/tmp}/kiterm-installer-test.XXXXXX")
trap 'rm -rf "$work"' EXIT HUP INT TERM
export TEST_ROOT="$work" HOME="$work/home with spaces"
mkdir -p "$work/bin" "$HOME/.config/kiterm"
printf 'user configuration\n' > "$HOME/.config/kiterm/config.toml"
export PATH="$work/bin:$PATH" TEST_OS=Darwin TEST_ARCH=arm64 TEST_TAG=1.1.2
cat > "$work/bin/uname" <<'STUB'
#!/bin/sh
case "$1" in -s) echo "$TEST_OS";; -m) echo "$TEST_ARCH";; esac
STUB
cat > "$work/bin/sysctl" <<'STUB'
#!/bin/sh
[ "$*" = '-in sysctl.proc_translated' ] || exit 1
[ "${TEST_SYSCTL_FAIL:-0}" = 0 ] || exit 1
echo "${TEST_TRANSLATED:-0}"
STUB
cat > "$work/bin/curl" <<'STUB'
#!/bin/sh
set -eu
out=''
url=''
while [ "$#" -gt 0 ]; do
    case "$1" in
        -o) out=$2; shift;;
        -w|--proto|--proto-redir|--retry) shift;;
        https:*) url=$1;;
    esac
    shift
done
printf '%s\n' "$url" >> "$TEST_ROOT/downloads"
case "$url" in
    */latest) printf 'https://github.com/kiryokulabs/kiterm/releases/tag/%s' "$TEST_TAG";;
    *.sha256)
        hash=$(printf 'package fixture\n' | shasum -a 256)
        hash=${hash%% *}
        [ "${TEST_BAD_HASH:-0}" = 0 ] || hash=aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
        printf '%s  ignored-filename\n' "$hash" > "$out";;
    *)
        [ "${TEST_DOWNLOAD_FAIL:-0}" = 0 ] || exit 22
        printf 'package fixture\n' > "$out";;
esac
STUB
cat > "$work/bin/hdiutil" <<'STUB'
#!/bin/sh
set -eu
echo "$1" >> "$TEST_ROOT/mount-actions"
case "$1" in
    attach)
        [ "${TEST_MOUNT_FAIL:-0}" = 0 ] || exit 1
        while [ "$1" != -mountpoint ]; do shift; done
        mkdir -p "$2/Kiterm.app/Contents/MacOS"
        printf 'new app\n' > "$2/Kiterm.app/Contents/MacOS/kiterm"
        chmod +x "$2/Kiterm.app/Contents/MacOS/kiterm";;
    detach) exit 0;;
    *) exit 1;;
esac
STUB
cat > "$work/bin/ditto" <<'STUB'
#!/bin/sh
cp -R "$1" "$2"
STUB
cat > "$work/bin/codesign" <<'STUB'
#!/bin/sh
[ "${TEST_SIGNATURE_FAIL:-0}" = 0 ]
STUB
cat > "$work/bin/mv" <<'STUB'
#!/bin/sh
if [ "${TEST_MOVE_FAIL:-0}" = 1 ] && [ "$2" = "$HOME/Applications/Kiterm.app" ]; then
    case "$1" in */.kiterm-install.*/Kiterm.app) exit 1;; esac
fi
exec /bin/mv "$@"
STUB
cat > "$work/bin/id" <<'STUB'
#!/bin/sh
echo "${TEST_UID:-1000}"
STUB
cat > "$work/bin/sudo" <<'STUB'
#!/bin/sh
echo sudo >> "$TEST_ROOT/apt-actions"
exec "$@"
STUB
cat > "$work/bin/apt-get" <<'STUB'
#!/bin/sh
set -eu
[ "$1" = install ] && [ "$2" = -y ] && [ -f "$3" ]
echo "$3" >> "$TEST_ROOT/apt-actions"
[ "${TEST_APT_FAIL:-0}" = 0 ]
STUB
if ! command -v sha256sum >/dev/null 2>&1; then
    cat > "$work/bin/sha256sum" <<'STUB'
#!/bin/sh
exec shasum -a 256 "$@"
STUB
fi
chmod +x "$work/bin/"*
must_fail() {
    if "$@" > "$work/failure-output" 2>&1; then
        echo 'Expected installer failure' >&2; exit 1
    fi
}
sh "$installer" --help >/dev/null
test ! -f "$work/downloads"
must_fail sh "$installer" unexpected
must_fail env TEST_ARCH=x86_64 sh "$installer"
must_fail env TEST_ARCH=x86_64 TEST_SYSCTL_FAIL=1 sh "$installer"
test ! -f "$work/downloads"
must_fail env TEST_TAG=invalid sh "$installer"
must_fail env TEST_DOWNLOAD_FAIL=1 sh "$installer"
must_fail env TEST_BAD_HASH=1 sh "$installer"
test ! -d "$HOME/Applications"
test ! -f "$work/mount-actions"
must_fail env TEST_MOUNT_FAIL=1 sh "$installer"
must_fail env TEST_SIGNATURE_FAIL=1 sh "$installer"
tail -1 "$work/mount-actions" | grep -qx detach
test ! -d "$HOME/Applications"
# Plain and v-prefixed tags both map to versioned assets without a v.
sh "$installer"
grep -q '/download/1.1.2/Kiterm-1.1.2-macos-arm64.dmg$' "$work/downloads"
app="$HOME/Applications/Kiterm.app/Contents/MacOS/kiterm"
grep -qx 'new app' "$app"
# An Apple Silicon Mac running the installer under Rosetta still needs arm64.
TEST_ARCH=x86_64 TEST_TRANSLATED=1 sh "$installer" > "$work/rosetta-output"
grep -q 'Downloading Kiterm 1.1.2 for Darwin/arm64' "$work/rosetta-output"
grep -qx 'new app' "$app"
printf 'previous app\n' > "$app"
must_fail env TEST_MOVE_FAIL=1 sh "$installer"
grep -qx 'previous app' "$app"
cat "$installer" | TEST_TAG=v1.1.2 sh
grep -q '/download/v1.1.2/Kiterm-1.1.2-macos-arm64.dmg$' "$work/downloads"
grep -qx 'new app' "$app"
tail -1 "$work/mount-actions" | grep -qx detach
export TEST_OS=Linux TEST_ARCH=x86_64
must_fail env TEST_ARCH=aarch64 sh "$installer"
must_fail env TEST_BAD_HASH=1 sh "$installer"
test ! -f "$work/apt-actions"
sh "$installer"
grep -qx sudo "$work/apt-actions"
grep -q '/download/1.1.2/kiterm-1.1.2-linux-amd64.deb$' "$work/downloads"
rm "$work/apt-actions"
TEST_UID=0 sh "$installer"
if grep -qx sudo "$work/apt-actions"; then
    echo 'Root installation invoked sudo' >&2; exit 1
fi
must_fail env TEST_APT_FAIL=1 sh "$installer"
grep -qx 'user configuration' "$HOME/.config/kiterm/config.toml"
test -z "$(find "$HOME/Applications" -name '.kiterm-install.*' -print)"
printf 'Installer contract tests passed (mocked platform tools and downloads).\n'
