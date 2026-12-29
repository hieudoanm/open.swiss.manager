#!/usr/bin/env bash
# Build swiss-manager-rune and package it as a macOS .app bundle plus a drag-install
# DMG. Pass an Apple Rust target triple to package a non-native architecture.
#
#   ./scripts/package-app.sh                         # native macOS architecture
#   ./scripts/package-app.sh x86_64-apple-darwin     # Intel build from ARM
set -euo pipefail

APP_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
REPO_ROOT="$(cd "$APP_DIR/../../../.." && pwd)"
DIST="$APP_DIR/target/dist"
APP_NAME="Swiss Manager"
BIN="swiss-manager-rune"
BUNDLE_ID="io.github.hieudoanm.open.swiss.manager.rune"
ICON_PNG="$REPO_ROOT/assets/branding/png/square.png"

usage() {
  cat <<'USAGE'
Usage: package-app.sh [aarch64-apple-darwin|x86_64-apple-darwin]

Build the release swiss-manager-rune binary, assemble Swiss Manager.app, ad-hoc sign it,
and write a per-architecture drag-install DMG under target/dist/.
USAGE
}

if [[ "${1:-}" == "-h" || "${1:-}" == "--help" ]]; then
  usage
  exit 0
fi
if [[ $# -gt 1 ]]; then
  usage >&2
  exit 2
fi

[[ "$(uname -s)" == "Darwin" ]] || {
  echo "error: .app packaging requires macOS" >&2
  exit 1
}

HOST_TRIPLE="$(rustc -vV | awk '/^host:/ { print $2 }')"
TARGET_EXPLICIT=false
if [[ $# -eq 1 ]]; then
  TARGET_EXPLICIT=true
fi
TARGET_TRIPLE="${1:-$HOST_TRIPLE}"
case "$TARGET_TRIPLE" in
  aarch64-apple-darwin | x86_64-apple-darwin) ;;
  *)
    echo "error: unsupported macOS target: $TARGET_TRIPLE" >&2
    exit 2
    ;;
esac

for tool in cargo rustup sips iconutil hdiutil codesign shasum; do
  command -v "$tool" >/dev/null 2>&1 || {
    echo "error: $tool is required" >&2
    exit 1
  }
done
[[ -f "$ICON_PNG" ]] || {
  echo "error: icon source not found: $ICON_PNG" >&2
  exit 1
}

cd "$APP_DIR"
# Cargo output lands in the workspace-root target/ when the crate is a
# workspace member, otherwise in the crate-local target/.
TARGET_DIR="$(cargo metadata --format-version 1 --no-deps 2>/dev/null | tr ',' '\n' | sed -n 's/.*"target_directory":"\([^"]*\)".*/\1/p' | head -1)"
TARGET_DIR="${TARGET_DIR:-$APP_DIR/target}"
if [[ "$TARGET_TRIPLE" == "$HOST_TRIPLE" && "$TARGET_EXPLICIT" == false ]]; then
  cargo build --release --locked
  BINARY="$TARGET_DIR/release/$BIN"
else
  installed_targets="$(rustup target list --installed)"
  if ! grep -qx "$TARGET_TRIPLE" <<< "$installed_targets"; then
    rustup target add "$TARGET_TRIPLE"
  fi
  cargo build --release --locked --target "$TARGET_TRIPLE"
  BINARY="$TARGET_DIR/$TARGET_TRIPLE/release/$BIN"
fi
[[ -f "$BINARY" ]] || {
  echo "error: build did not produce $BINARY" >&2
  exit 1
}

mkdir -p "$DIST"
ICONSET="$DIST/swiss-manager-rune.iconset"
ICON_ICNS="$DIST/swiss-manager-rune.icns"
rm -rf "$ICONSET"
mkdir -p "$ICONSET"
for size in 16 32 128 256 512; do
  sips -z "$size" "$size" "$ICON_PNG" --out "$ICONSET/icon_${size}x${size}.png" >/dev/null
  sips -z "$((size * 2))" "$((size * 2))" "$ICON_PNG" --out "$ICONSET/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$ICONSET" -o "$ICON_ICNS"

APP="$DIST/stage-$TARGET_TRIPLE/$APP_NAME.app"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BINARY" "$APP/Contents/MacOS/$BIN"
cp "$ICON_ICNS" "$APP/Contents/Resources/$BIN.icns"
chmod +x "$APP/Contents/MacOS/$BIN"

VERSION="$(awk -F'"' '/^version = / { print $2; exit }' "$APP_DIR/Cargo.toml")"
cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleDevelopmentRegion</key><string>en</string>
  <key>CFBundleDisplayName</key><string>$APP_NAME</string>
  <key>CFBundleExecutable</key><string>$BIN</string>
  <key>CFBundleIdentifier</key><string>$BUNDLE_ID</string>
  <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
  <key>CFBundleIconFile</key><string>$BIN</string>
  <key>CFBundleName</key><string>$APP_NAME</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$VERSION</string>
  <key>CFBundleVersion</key><string>$VERSION</string>
  <key>LSMinimumSystemVersion</key><string>14.0</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSPrincipalClass</key><string>NSApplication</string>
</dict>
</plist>
PLIST
printf 'APPL????' > "$APP/Contents/PkgInfo"

codesign --force --sign - "$APP"

DMG="$DIST/swiss-manager-rune-$TARGET_TRIPLE.dmg"
STAGING="$DIST/dmg-staging-$TARGET_TRIPLE"
rm -rf "$DMG" "$DMG.sha256" "$STAGING"
mkdir -p "$STAGING"
cp -R "$APP" "$STAGING/$APP_NAME.app"
ln -sf /Applications "$STAGING/Applications"
hdiutil create \
  -volname "$APP_NAME" \
  -srcfolder "$STAGING" \
  -ov -format UDZO \
  "$DMG" >/dev/null
rm -rf "$STAGING"
shasum -a 256 "$DMG" | sed "s|$DIST/||" > "$DMG.sha256"

if [[ "$TARGET_TRIPLE" == "$HOST_TRIPLE" ]]; then
  rm -rf "$DIST/$APP_NAME.app"
  cp -R "$APP" "$DIST/$APP_NAME.app"
  echo "Wrote $DIST/$APP_NAME.app"
fi

echo "Wrote $APP"
echo "Wrote $DMG"
