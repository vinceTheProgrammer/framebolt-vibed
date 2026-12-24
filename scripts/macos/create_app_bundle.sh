#!/bin/bash
# Assemble target/release/framebolt.app from a built binary plus res/macos.
#
# Usage: ./scripts/macos/create_app_bundle.sh <rust-target-triple>
#   e.g. ./scripts/macos/create_app_bundle.sh aarch64-apple-darwin
#
# Run ./scripts/macos/bundle_gstreamer.sh afterwards to embed GStreamer.
set -euo pipefail

TARGET="${1:?usage: $0 <rust-target-triple>}"

BIN="target/${TARGET}/release/framebolt"
APP="${APP_PATH:-target/release/framebolt.app}"
RES="res/macos"

VERSION="$(cargo metadata --format-version 1 --no-deps | python3 -c 'import json,sys; print(json.load(sys.stdin)["packages"][0]["version"])')"

if [[ ! -f "$BIN" ]]; then
    echo "ERROR: binary not found: $BIN (build it with cargo build --release --target $TARGET)"
    exit 1
fi

echo "Creating $APP (version $VERSION, target $TARGET)"

rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"

cp "$BIN" "$APP/Contents/MacOS/framebolt"

# ---- Info.plist -------------------------------------------------------------
PLIST="$APP/Contents/Info.plist"
cp "$RES/Info.plist" "$PLIST"

/usr/libexec/PlistBuddy -c "Set :CFBundleVersion $VERSION" "$PLIST"
/usr/libexec/PlistBuddy -c "Set :CFBundleShortVersionString $VERSION" "$PLIST"
/usr/libexec/PlistBuddy -c "Add :CFBundleIconFile string framebolt" "$PLIST" 2>/dev/null \
    || /usr/libexec/PlistBuddy -c "Set :CFBundleIconFile framebolt" "$PLIST"
/usr/libexec/PlistBuddy -c "Add :CFBundlePackageType string APPL" "$PLIST" 2>/dev/null || true

plutil -lint "$PLIST"

# ---- Icon -------------------------------------------------------------------
# iconutil wants a directory ending in .iconset containing icon_NxN[@2x].png,
# which is exactly what the AppIcon.appiconset already holds.
ICONSET="$(mktemp -d)/framebolt.iconset"
mkdir -p "$ICONSET"
cp "$RES/Assets.xcassets/AppIcon.appiconset/"icon_*.png "$ICONSET/"
iconutil -c icns "$ICONSET" -o "$APP/Contents/Resources/framebolt.icns"
rm -rf "$(dirname "$ICONSET")"

echo "App bundle contents:"
find "$APP" -maxdepth 3 -print
