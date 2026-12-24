#!/bin/bash
# Install the official (universal arm64 + x86_64) GStreamer.framework from
# gstreamer.freedesktop.org into /Library/Frameworks.
#
# Used for the macOS Intel build, which is cross-compiled on an Apple Silicon
# runner: Homebrew only provides arm64 libraries there, and no longer ships
# bottles for Intel at all (it builds GStreamer and ~90 deps from source).
set -euo pipefail

GST_VERSION="1.28.10"
BASE_URL="https://gstreamer.freedesktop.org/data/pkg/osx/${GST_VERSION}"

# name|sha256 (from the .sha256sum files published next to each package)
PACKAGES=(
    "gstreamer-1.0-${GST_VERSION}-universal.pkg|aefcfc170d13fdefc88823bfd0705da5e6cf7d9e99fd4c6f97145777aa3a67b9"
    "gstreamer-1.0-devel-${GST_VERSION}-universal.pkg|1ba986f922cf2c939b4cf43492f683cb787c4aa8ef52b43b6239c6f6dc5c6a40"
)

WORK_DIR="$(mktemp -d)"
trap 'rm -rf "$WORK_DIR"' EXIT

for entry in "${PACKAGES[@]}"; do
    name="${entry%%|*}"
    sha="${entry##*|}"

    echo "==> Downloading $name"
    curl -fL --retry 3 -o "$WORK_DIR/$name" "$BASE_URL/$name"

    echo "$sha  $WORK_DIR/$name" | shasum -a 256 -c -

    echo "==> Installing $name"
    sudo installer -pkg "$WORK_DIR/$name" -target /
    rm -f "$WORK_DIR/$name"
done

GST_PREFIX="/Library/Frameworks/GStreamer.framework/Versions/1.0"

test -f "$GST_PREFIX/lib/pkgconfig/gstreamer-1.0.pc"
lipo -archs "$GST_PREFIX/lib/libgstreamer-1.0.0.dylib"

echo "==> GStreamer.framework ${GST_VERSION} installed at $GST_PREFIX"
