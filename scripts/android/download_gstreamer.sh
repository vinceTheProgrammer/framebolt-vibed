#!/usr/bin/env bash
set -euo pipefail

GST_DEV_URL="https://github.com/vinceTheProgrammer/gstreamer-android-universal-dynamic-build/releases/download/v1.27.2.1/gstreamer-1.0-android-universal-1.27.2.1.tar.xz"
GST_RUNTIME_URL="https://github.com/vinceTheProgrammer/gstreamer-android-universal-dynamic-build/releases/download/v1.27.2.1/gstreamer-1.0-android-universal-1.27.2.1-runtime.tar.xz"

# The archives are streamed straight into tar (no .tar.xz kept on disk).
# The full dev SDK unpacks to ~6 GB, which together with the runtime and the
# staged copies was enough to exhaust the disk of a GitHub-hosted runner.
# The build only needs the arm64 headers, pkg-config files and Java sources
# from it (see build_debug.sh / stage_gstreamer.sh); the libraries that are
# linked and packaged come from the runtime archive.
GST_DEV_MEMBERS=(
  arm64/include
  arm64/lib/pkgconfig
  arm64/lib/glib-2.0
  arm64/share/gst-android
)

echo "Downloading GStreamer Android SDK (headers, pkg-config, Java sources)..."

mkdir -p gstreamer-android
curl -fL --retry 3 "$GST_DEV_URL" | tar -xJ -C gstreamer-android "${GST_DEV_MEMBERS[@]}"

echo "Downloading GStreamer Android Runtime..."

mkdir -p gstreamer-android-runtime
curl -fL --retry 3 "$GST_RUNTIME_URL" | tar -xJ -C gstreamer-android-runtime

du -sh gstreamer-android gstreamer-android-runtime
