#!/bin/sh
# Apple Silicon only. Ad-hoc signed, deliberately NOT notarized.
set -eu
[ "$(uname -s)" = Darwin ] && [ "$(uname -m)" = arm64 ] || {
    echo "Packaging requires an Apple Silicon Mac (arm64)." >&2; exit 1;
}
cd "$(dirname "$0")/.."
sh scripts/bundle-macos.sh
[ "$(lipo -archs target/Kiterm.app/Contents/MacOS/kiterm)" = arm64 ] || {
    echo "Expected an arm64-only Kiterm executable." >&2; exit 1;
}
codesign --verify --deep --strict target/Kiterm.app
package_id=$(cargo pkgid -p kiterm-app)
version=${package_id##*@}
out="$PWD/target/packages"
mkdir -p "$out"
stage=$(mktemp -d "${TMPDIR:-/tmp}/kiterm-dmg.XXXXXX")
trap 'rm -rf "$stage"' EXIT HUP INT TERM
mkdir "$stage/contents"
ditto target/Kiterm.app "$stage/contents/Kiterm.app"
ln -s /Applications "$stage/contents/Applications"
cat > "$stage/contents/READ ME.txt" <<'NOTICE'
Install: drag Kiterm.app into Applications, then open it.
This build is ad-hoc signed, NOT signed with Developer ID or notarized by Apple.
If macOS blocks first launch, only if you trust this download:
try opening Kiterm, then System Settings > Privacy & Security > Open Anyway.
Managed Macs may not permit this. Do not disable Gatekeeper globally.
NOTICE
name="Kiterm-${version}-macos-arm64.dmg"
# Failed creation must not replace a previous good package.
printf 'Creating DMG...\n'
# Native progress/errors follow the macOS UI language, not the shell locale.
if ! hdiutil create -quiet -volname Kiterm -srcfolder "$stage/contents" -format UDZO \
    -ov "$stage/package.dmg" >/dev/null 2>&1; then
    echo "DMG creation failed. Check disk space and macOS disk-image services." >&2
    exit 1
fi
printf 'Verifying DMG...\n'
if ! hdiutil verify "$stage/package.dmg" -quiet >/dev/null 2>&1; then
    echo "DMG verification failed. The previous installer has not been replaced." >&2
    exit 1
fi
mv "$stage/package.dmg" "$out/$name"
(cd "$out" && shasum -a 256 "$name" > "$name.sha256")
printf 'Created %s\n' "$out/$name"
