#!/usr/bin/env bash
# Build Framebolt for iOS and install and launch it on a connected iPhone,
# from Linux (or macOS), using xtool (https://github.com/xtool-org/xtool).
#
# Usage: ./scripts/ios/run.sh [--release] [xtool dev subcommand and options]
#   ./scripts/ios/run.sh                 debug build, install and launch
#   ./scripts/ios/run.sh --release       optimized build (much faster on device)
#   ./scripts/ios/run.sh build           build res/ios/xtool/framebolt.app only
#   ./scripts/ios/run.sh build --ipa     build an .ipa only
#
# One-time setup: install xtool, run `xtool setup` (Apple ID sign-in and the
# iOS SDK from Xcode.xip), plug in and trust the iPhone, enable Developer Mode
# on it, and `rustup target add aarch64-apple-ios`.
set -euo pipefail

cd "$(dirname "$0")/../.."
ROOT=$(pwd)

PROFILE=debug
CARGO_PROFILE=()
if [[ "${1:-}" == "--release" ]]; then
    PROFILE=release
    CARGO_PROFILE=(--release)
    shift
fi
XTOOL_ARGS=("$@")
[[ ${#XTOOL_ARGS[@]} -eq 0 ]] && XTOOL_ARGS=(run)
[[ "$PROFILE" == release ]] && XTOOL_ARGS+=(--configuration release)

TARGET=aarch64-apple-ios
export IPHONEOS_DEPLOYMENT_TARGET="${IPHONEOS_DEPLOYMENT_TARGET:-15.0}"

# C code in Rust dependencies is compiled against the iOS SDK. On macOS the cc
# crate finds it with xcrun; elsewhere point SDKROOT at the one xtool installed.
if ! command -v xcrun >/dev/null 2>&1 && [[ -z "${SDKROOT:-}" ]]; then
    SDK="${XTOOL_SWIFT_SDK:-$HOME/.swiftpm/swift-sdks/darwin.artifactbundle}/Developer/Platforms/iPhoneOS.platform/Developer/SDKs/iPhoneOS.sdk"
    if [[ ! -d "$SDK" ]]; then
        echo "ERROR: iOS SDK not found at $SDK"
        echo "Run 'xtool setup' first, or set SDKROOT to an iPhoneOS.sdk."
        exit 1
    fi
    export SDKROOT="$SDK"
fi

echo "Building the Rust library ($PROFILE)..."
cargo build -p framebolt-ios --lib --target "$TARGET" "${CARGO_PROFILE[@]}"

# Package.swift links res/ios/rust-lib/libframebolt_ios.a. Copy rather than
# link, so SwiftPM sees a new file (and relinks) after every Rust build.
mkdir -p res/ios/rust-lib
cp "target/$TARGET/$PROFILE/libframebolt_ios.a" res/ios/rust-lib/

cd res/ios
echo "Running xtool dev ${XTOOL_ARGS[*]}..."
exec xtool dev "${XTOOL_ARGS[@]}"
