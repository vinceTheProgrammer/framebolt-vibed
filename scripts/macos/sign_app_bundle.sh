#!/bin/bash
# Sign target/release/framebolt.app.
#
# Usage: ./scripts/macos/sign_app_bundle.sh [path/to/framebolt.app]
#
# Run this last, after create_app_bundle.sh and bundle_gstreamer.sh:
# install_name_tool (used while bundling GStreamer) invalidates existing
# signatures, and Apple Silicon refuses to run unsigned or badly signed code.
#
# With no SIGN_IDENTITY this makes an ad-hoc signature ("-"), which is free
# and lets the app run after the user approves it once (System Settings ->
# Privacy & Security -> Open Anyway). It does not remove the Gatekeeper
# "could not be verified" warning; that needs a Developer ID certificate plus
# notarization. Set SIGN_IDENTITY to a Developer ID identity to use one.
set -euo pipefail

APP="${1:-${APP_PATH:-target/release/framebolt.app}}"
IDENTITY="${SIGN_IDENTITY:--}"

if [[ ! -d "$APP" ]]; then
    echo "ERROR: app bundle not found: $APP"
    exit 1
fi

sign_args=(--force --sign "$IDENTITY")
if [[ "$IDENTITY" == "-" ]]; then
    echo "Signing $APP ad-hoc"
    sign_args+=(--timestamp=none)
else
    echo "Signing $APP with identity: $IDENTITY"
    # Hardened runtime and a secure timestamp are required for notarization.
    sign_args+=(--timestamp --options runtime)
fi

main_bin="$APP/Contents/MacOS/framebolt"

# Homebrew installs files read-only; make the bundle owner-writable so users
# can run `xattr -dr com.apple.quarantine` on it (and codesign can rewrite).
chmod -R u+w "$APP"

# codesign fails with a bare "No such file or directory" on dangling symlinks,
# so name them up front.
dangling="$(find "$APP" -type l ! -exec test -e {} \; -print)"
if [[ -n "$dangling" ]]; then
    echo "ERROR: dangling symlinks in the bundle:"
    while IFS= read -r link; do
        echo "  $link -> $(readlink "$link")"
    done <<< "$dangling"
    exit 1
fi

# Nested code has to be signed before the bundle that contains it.
count=0
while IFS= read -r -d '' file; do
    [[ "$file" == "$main_bin" ]] && continue
    if file -b "$file" | grep -q 'Mach-O'; then
        chmod u+w "$file"
        codesign "${sign_args[@]}" "$file"
        count=$((count + 1))
    fi
done < <(find "$APP/Contents" -type f -print0)
echo "Signed $count nested Mach-O files"

# Signing the bundle signs the main executable and seals the resources.
codesign "${sign_args[@]}" "$APP"

codesign --verify --deep --strict --verbose=2 "$APP"
codesign --display --verbose=2 "$APP" 2>&1 | grep -E '^(Identifier|Format|Signature|TeamIdentifier)='
