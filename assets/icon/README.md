# Kiterm application icon

The mark is the exact Japanese character **気** (U+6C17, ki), rendered in off-white
on a restrained dark tile. It does not replace terminal-tab icons.

- `kiterm.svg`: editable design source (text rendered with Hiragino Sans/Noto CJK).
- `kiterm.png`: 1024px raster used by native macOS Dock setup.
- `window.png`: 256px raster decoded once and shared by native viewports.
- `kiterm.icns`: multi-resolution macOS bundle resource, including Retina sizes.

The shipped raster assets do not require a Japanese font on the user's machine.
Cargo and the bundle script use the committed assets directly; they require no
image-generation tools. Local asset generation used librsvg/ImageMagick, not a
new application dependency. Do not redistribute system font files.

`set_application_icon` is isolated in the platform crate. macOS receives the icon
through AppKit even for `cargo run`; the bundle declares CFBundleIconFile and
installs the ICNS in Contents/Resources. Other platforms receive the winit icon
where supported. Wayland launchers may require a future desktop-entry install;
Linux execution/display is not claimed as tested here.

Build the local macOS application with `sh scripts/bundle-macos.sh`, then
`open target/Kiterm.app`. The bundle was generated and its plist, icon resource,
AppKit image decoding and ad-hoc signature validated locally. Native Dock/Finder
visual acceptance has not been manually inspected.

Automation-only observation: direct bundled-process launch exited with status 1
and LaunchServices returned -10827 (kLSNoExecutableErr), despite the executable
existing and strict signature/plist checks passing. The user confirmed on
2026-11-27 that Finder opens the .app successfully in their normal desktop session.
Do not treat the automation result as a confirmed application launch defect.
Downloads on other Macs/Gatekeeper still require separate release validation.
