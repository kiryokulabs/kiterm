#!/bin/sh
set -eu
[ "$(uname -s)" = Darwin ] || { echo "macOS is required" >&2; exit 1; }
cd "$(dirname "$0")/.."
cargo build --release --locked -p kiterm-app
package_id=$(cargo pkgid -p kiterm-app)
version=${package_id##*@}
bundle=target/Kiterm.app
mkdir -p "$bundle/Contents/MacOS" "$bundle/Contents/Resources"
rm -f "$bundle/Contents/MacOS/kiterm"
cp target/release/kiterm-app "$bundle/Contents/MacOS/kiterm"
cp assets/icon/kiterm.icns "$bundle/Contents/Resources/Kiterm.icns"
mkdir -p "$bundle/Contents/Resources/licenses"
cp assets/fonts/LICENSE-*.txt "$bundle/Contents/Resources/licenses/"
cp LICENSE TRADEMARKS.md "$bundle/Contents/Resources/licenses/"
cat > "$bundle/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>Kiterm</string>
<key>CFBundleDisplayName</key><string>Kiterm</string>
<key>CFBundleIdentifier</key><string>dev.kiterm.terminal</string>
<key>CFBundleExecutable</key><string>kiterm</string>
<key>CFBundleIconFile</key><string>Kiterm.icns</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>$version</string>
<key>CFBundleVersion</key><string>$version</string>
<key>LSMinimumSystemVersion</key><string>12.0</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
codesign --force --sign - "$bundle"
printf 'Created %s\n' "$bundle"
