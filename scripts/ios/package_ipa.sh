#!/usr/bin/env bash
# Wrap the framebolt-ios binary in framebolt.app and zip it as an unsigned .ipa.
#
# Usage: ./scripts/ios/package_ipa.sh [rust-target-triple]
#   default target: aarch64-apple-ios (device)
#
# Build the binary first:
#   cargo build --release -p framebolt-ios --target aarch64-apple-ios
#
# On macOS, the launch storyboard and the app icon asset catalog are compiled
# with ibtool/actool. Elsewhere those steps are skipped with a warning; the
# bundle still runs, but with no icon and a letterboxed launch.
#
# The .ipa is unsigned: re-sign it with your own identity, or install it with
# a sideloading tool (AltStore, Sideloadly, xtool, ...).
set -euo pipefail

TARGET="${1:-aarch64-apple-ios}"
MIN_IOS="${IPHONEOS_DEPLOYMENT_TARGET:-15.0}"

BIN="target/${TARGET}/release/framebolt-ios"
RES="res/ios"
WORK="target/ios-package/${TARGET}"
APP="${WORK}/Payload/framebolt.app"
OUT_DIR="dist/ios"

VERSION="$(cargo metadata --format-version 1 --no-deps | python3 -c 'import json,sys; print(json.load(sys.stdin)["packages"][0]["version"])')"

case "$TARGET" in
    aarch64-apple-ios)
        PLATFORM=iphoneos
        SUFFIX=ios-arm64
        ;;
    aarch64-apple-ios-sim|x86_64-apple-ios)
        PLATFORM=iphonesimulator
        SUFFIX="ios-simulator-${TARGET%%-*}"
        ;;
    *)
        echo "ERROR: unsupported target: $TARGET"
        exit 1
        ;;
esac

if [[ ! -f "$BIN" ]]; then
    echo "ERROR: binary not found: $BIN"
    echo "Build it with: cargo build --release -p framebolt-ios --target $TARGET"
    exit 1
fi

echo "Packaging Framebolt $VERSION for $TARGET ($PLATFORM)"

rm -rf "$WORK"
mkdir -p "$APP" "$OUT_DIR"

# ---- Executable --------------------------------------------------------------
cp "$BIN" "$APP/framebolt"
chmod 755 "$APP/framebolt"

# ---- Launch storyboard & asset catalog (macOS only) --------------------------
PARTIAL_PLIST="${WORK}/assets-partial.plist"

if command -v xcrun >/dev/null 2>&1; then
    echo "Compiling LaunchScreen.storyboard..."
    xcrun ibtool \
        --errors --warnings \
        --minimum-deployment-target "$MIN_IOS" \
        --target-device iphone --target-device ipad \
        --compile "$APP/LaunchScreen.storyboardc" \
        "$RES/LaunchScreen.storyboard"

    echo "Compiling Assets.xcassets..."
    xcrun actool \
        --compile "$APP" \
        --platform "$PLATFORM" \
        --minimum-deployment-target "$MIN_IOS" \
        --target-device iphone --target-device ipad \
        --app-icon AppIcon \
        --output-partial-info-plist "$PARTIAL_PLIST" \
        "$RES/Assets.xcassets" >/dev/null
else
    echo "[warn] xcrun not found: skipping storyboard and asset catalog compilation"
fi

# ---- Info.plist --------------------------------------------------------------
python3 - "$RES/Info.plist" "$APP/Info.plist" "$PARTIAL_PLIST" "$VERSION" "$MIN_IOS" "$PLATFORM" <<'PY'
import os
import plistlib
import sys

src, dst, partial, version, min_ios, platform = sys.argv[1:]

with open(src, "rb") as f:
    info = plistlib.load(f)

info["CFBundleVersion"] = version
info["CFBundleShortVersionString"] = version
info["CFBundleExecutable"] = "framebolt"
info["CFBundlePackageType"] = "APPL"
info["MinimumOSVersion"] = min_ios
info["CFBundleSupportedPlatforms"] = ["iPhoneOS" if platform == "iphoneos" else "iPhoneSimulator"]
info["UIDeviceFamily"] = [1, 2]  # iPhone + iPad
info.setdefault("CFBundleDevelopmentRegion", "en")
info.setdefault("CFBundleInfoDictionaryVersion", "6.0")

# Icon keys (CFBundleIcons, ...) that actool generates for the asset catalog.
if os.path.exists(partial):
    with open(partial, "rb") as f:
        info.update(plistlib.load(f))

with open(dst, "wb") as f:
    plistlib.dump(info, f, fmt=plistlib.FMT_BINARY)

print(f"Wrote {dst}")
PY

printf 'APPL????' > "$APP/PkgInfo"

# ---- .ipa --------------------------------------------------------------------
IPA="$(pwd)/${OUT_DIR}/framebolt-${VERSION}-${SUFFIX}-unsigned.ipa"
rm -f "$IPA"
(cd "$WORK" && zip -qry "$IPA" Payload)

echo "App bundle contents:"
find "$APP" -maxdepth 2 -print
echo "Created $IPA"
