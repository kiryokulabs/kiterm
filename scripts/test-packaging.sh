#!/bin/sh
# Portable contract tests: fake build/system tools, real filesystem/tar/checksums.
# These tests do NOT claim to compile or run a Linux binary on macOS.
set -eu
cd "$(dirname "$0")/.."
work=$(mktemp -d "${TMPDIR:-/tmp}/kiterm-packaging-test.XXXXXX")
trap 'rm -rf "$work"' EXIT HUP INT TERM
mkdir -p "$work/repo/scripts" "$work/repo/assets" "$work/bin"
cp scripts/package-*.sh scripts/bundle-macos.sh "$work/repo/scripts/"
cp -R assets/icon "$work/repo/assets/"
cp -R assets/fonts "$work/repo/assets/"
cp config.example.toml "$work/repo/"
cp LICENSE TRADEMARKS.md "$work/repo/"
export TEST_ROOT="$work" TEST_OS=Linux TEST_ARCH=x86_64
export PATH="$work/bin:$PATH"
cat > "$work/bin/uname" <<'STUB'
#!/bin/sh
case "$1" in -s) echo "$TEST_OS";; -m) echo "$TEST_ARCH";; *) exit 1;; esac
STUB
cat > "$work/bin/cargo" <<'STUB'
#!/bin/sh
case "$1" in
  pkgid) echo 'path+file:///fixture#kiterm-app@2.3.4-beta.1';;
  build)
    mkdir -p target/release
    printf '#!/bin/sh\nexit 0\n' > target/release/kiterm-app
    chmod +x target/release/kiterm-app;;
  *) exit 1;;
esac
STUB
cat > "$work/bin/file" <<'STUB'
#!/bin/sh
echo 'ELF 64-bit LSB pie executable, x86-64'
STUB
cat > "$work/bin/dpkg-shlibdeps" <<'STUB'
#!/bin/sh
[ -f debian/control ] || exit 1
[ "${TEST_FAIL_SHLIBS:-0}" = 0 ] || exit 1
echo 'shlibs:Depends=libc6 (>= 2.35), libgcc-s1 (>= 4.2)'
STUB
cat > "$work/bin/dpkg-deb" <<'STUB'
#!/bin/sh
case "$1" in
  --build)
    [ "$2" = --root-owner-group ] || exit 1
    cp -R "$3" "$TEST_ROOT/captured"
    printf 'fixture deb\n' > "$4";;
  --info) test -f "$2";;
  *) exit 1;;
esac
STUB
cat > "$work/bin/desktop-file-validate" <<'STUB'
#!/bin/sh
grep -qx 'Exec=/usr/bin/kiterm' "$1"
STUB
# macOS has shasum rather than sha256sum.
if ! command -v sha256sum >/dev/null; then
    cat > "$work/bin/sha256sum" <<'STUB'
#!/bin/sh
exec shasum -a 256 "$@"
STUB
fi
chmod +x "$work/bin/"*
cd "$work/repo"
# Fail closed on an unsupported platform/architecture, before building.
if sh scripts/package-macos.sh >/dev/null 2>&1; then
    echo "macOS packaging accepted Linux" >&2; exit 1
fi
if TEST_ARCH=aarch64 sh scripts/package-linux.sh >/dev/null 2>&1; then
    echo "Linux packaging accepted ARM" >&2; exit 1
fi
if TEST_FAIL_SHLIBS=1 sh scripts/package-linux.sh >/dev/null 2>&1; then
    echo "Packaging ignored dependency detection failure" >&2; exit 1
fi
test ! -f target/packages/kiterm-2.3.4-beta.1-linux-amd64.deb
sh scripts/package-linux.sh
test -x "$work/captured/usr/bin/kiterm"
test -f "$work/captured/usr/share/icons/hicolor/128x128/apps/kiterm.png"
test -f "$work/captured/usr/share/doc/kiterm/LICENSE-Hack.txt"
cmp LICENSE "$work/captured/usr/share/doc/kiterm/LICENSE"
cmp TRADEMARKS.md "$work/captured/usr/share/doc/kiterm/TRADEMARKS.md"
grep -qx 'Version: 2.3.4~beta.1' "$work/captured/DEBIAN/control"
grep -qx 'Architecture: amd64' "$work/captured/DEBIAN/control"
grep -q 'Depends: libc6 (>= 2.35)' "$work/captured/DEBIAN/control"
grep -q 'libwayland-client0' "$work/captured/DEBIAN/control"
mkdir "$work/extracted"
tar -xzf target/packages/kiterm-2.3.4-beta.1-linux-x86_64.tar.gz -C "$work/extracted"
test -x "$work/extracted/kiterm-2.3.4-beta.1-linux-x86_64/kiterm"
test -f "$work/extracted/kiterm-2.3.4-beta.1-linux-x86_64/licenses/LICENSE-Hack.txt"
cmp LICENSE "$work/extracted/kiterm-2.3.4-beta.1-linux-x86_64/licenses/LICENSE"
cmp TRADEMARKS.md "$work/extracted/kiterm-2.3.4-beta.1-linux-x86_64/licenses/TRADEMARKS.md"
(cd target/packages && sha256sum -c ./*.sha256)
# Validate the Mac payload/architecture and image-error propagation with mock tools.
export TEST_OS=Darwin TEST_ARCH=arm64
cat > "$work/bin/lipo" <<'STUB'
#!/bin/sh
echo "${TEST_BINARY_ARCH:-arm64}"
STUB
cat > "$work/bin/codesign" <<'STUB'
#!/bin/sh
exit 0
STUB
cat > "$work/bin/ditto" <<'STUB'
#!/bin/sh
cp -R "$1" "$2"
STUB
cat > "$work/bin/hdiutil" <<'STUB'
#!/bin/sh
echo LOCALIZED_NATIVE_PROGRESS >&2
case "$1" in
  create)
    [ "${TEST_FAIL_IMAGE:-0}" = 0 ] || exit 1
    while [ $# -gt 0 ]; do
      if [ "$1" = -srcfolder ]; then source=$2; fi
      destination=$1
      shift
    done
    test -f "$source/Kiterm.app/Contents/Info.plist"
    test -L "$source/Applications"
    test "$(readlink "$source/Applications")" = /Applications
    test -f "$source/Kiterm.app/Contents/Resources/licenses/LICENSE-Hack.txt"
    grep -q 'NOT signed with Developer ID' "$source/READ ME.txt"
    printf 'fixture dmg\n' > "$destination";;
  verify) test -f "$2";;
  *) exit 1;;
esac
STUB
chmod +x "$work/bin/"*
if TEST_BINARY_ARCH=x86_64 sh scripts/package-macos.sh >/dev/null 2>&1; then
    echo "Mac packaging accepted Intel binary" >&2; exit 1
fi
sh scripts/package-macos.sh > "$work/mac-output.log" 2>&1
cmp LICENSE target/Kiterm.app/Contents/Resources/licenses/LICENSE
cmp TRADEMARKS.md target/Kiterm.app/Contents/Resources/licenses/TRADEMARKS.md
cat "$work/mac-output.log"
if grep -q LOCALIZED_NATIVE_PROGRESS "$work/mac-output.log"; then
    echo "Native localized output leaked into packaging messages" >&2; exit 1
fi
image=target/packages/Kiterm-2.3.4-beta.1-macos-arm64.dmg
before=$(shasum -a 256 "$image")
if TEST_FAIL_IMAGE=1 sh scripts/package-macos.sh > "$work/mac-failure.log" 2>&1; then
    echo "Mac packaging ignored image creation failure" >&2; exit 1
fi
grep -q '^DMG creation failed\.' "$work/mac-failure.log"
if grep -q LOCALIZED_NATIVE_PROGRESS "$work/mac-failure.log"; then
    echo "Native localized error leaked into packaging messages" >&2; exit 1
fi
test "$before" = "$(shasum -a 256 "$image")"
(cd target/packages && sha256sum -c ./*.sha256)
printf 'Packaging contract tests passed (mock tools; not native package/runtime validation).\n'

