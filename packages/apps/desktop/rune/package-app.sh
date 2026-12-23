#!/usr/bin/env bash
# Package the native macOS .app bundle: release build, icon, ad-hoc
# signature, zip + checksum in target/dist/.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
DIST="$ROOT/target/dist"
APP="$DIST/OpenSwissManager.app"

cd "$ROOT"
cargo build --release

rm -rf "$APP" "$DIST/OpenSwissManager-macos.zip" "$DIST/OpenSwissManager-macos.zip.sha256"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$ROOT/target/release/swiss-manager-rune" "$APP/Contents/MacOS/OpenSwissManager"
cp "$ROOT/packaging/OpenSwissManager.icns" "$APP/Contents/Resources/OpenSwissManager.icns"
chmod +x "$APP/Contents/MacOS/OpenSwissManager"

cat > "$APP/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleDevelopmentRegion</key><string>en</string>
  <key>CFBundleDisplayName</key><string>OpenSwissManager</string>
  <key>CFBundleExecutable</key><string>OpenSwissManager</string>
  <key>CFBundleIdentifier</key><string>com.openswissmanager.app</string>
  <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
  <key>CFBundleIconFile</key><string>OpenSwissManager</string>
  <key>CFBundleName</key><string>OpenSwissManager</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>0.0.1</string>
  <key>CFBundleVersion</key><string>1</string>
  <key>LSMinimumSystemVersion</key><string>14.0</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSPrincipalClass</key><string>NSApplication</string>
</dict>
</plist>
PLIST
printf 'APPL????' > "$APP/Contents/PkgInfo"

codesign --force --sign - "$APP"

cd "$DIST"
zip -qry OpenSwissManager-macos.zip OpenSwissManager.app
shasum -a 256 OpenSwissManager-macos.zip > OpenSwissManager-macos.zip.sha256

echo "Wrote $APP"
echo "Wrote $DIST/OpenSwissManager-macos.zip"
