notes for future me:
debian 12 VM framebolt 0.1.17 libxkbcommon-x11.so could not be loaded. Also had to install fuse.

2D Animation Plugin Platform*

*The "plugin platform" part is still wip lol

ALL INSTRUCTIONS BELOW ASSUME RUST IS INSTALLED (e.g. usage of the `cargo` command requires Rust)

All instructions below assume your current directory is the root of the project.

# Desktop
## Quickstart
### Run (debug)
```
cargo run
```
*Add `--release` to run the release version*

### Build (debug)
```
cargo build
```
*Add `--release` to run the release version*

## Linux
### AppImage
#### Prerequisites
1. Ensure `linuxdeploy` is installed
#### Build
```
cargo build --release
./scripts/linux/package_appimage.sh
```

### .deb
#### Prerequisites
1. Ensure `python3` is installed
2. Ensure `dpkg-deb` is installed
#### Build
```
cargo build --release
./scripts/linux/package_deb.sh
```
useful for testing:
```
podman run --rm -it \
    --platform linux/amd64 \
    -v "$PWD:/pkg" \
    ubuntu:24.04 \
    bash
```
then for a quick sanity check of the `.deb` using the ubuntu container you just entered:
```
apt update
apt install -y /pkg/framebolt_0.1.0_amd64.deb
```

## macOS
### Build
```
cargo build --bin framebolt --release --target aarch64-apple-darwin
./scripts/macos/create_app_bundle.sh aarch64-apple-darwin
./scripts/macos/bundle_gstreamer.sh
./scripts/macos/sign_app_bundle.sh
```
`sign_app_bundle.sh` must run last: bundling GStreamer rewrites library paths, which breaks the
signatures, and Apple Silicon won't run unsigned code. By default it signs ad-hoc (free).
### Opening a downloaded build
Release builds are ad-hoc signed but not notarized (that needs a paid Apple Developer ID), so macOS
says the app "could not be verified". To open it anyway, either:
- try to open it once, then go to System Settings → Privacy & Security and click **Open Anyway**, or
- remove the quarantine flag: `xattr -dr com.apple.quarantine /path/to/framebolt.app`
### No GPU / VMs
On machines where wgpu finds no GPU adapter (e.g. macOS VMs without Metal), Framebolt falls back to
OpenGL. Everything, the canvas included, still works: the artwork is drawn with egui's painter. Set `FRAMEBOLT_RENDERER=wgpu` or `=glow` to force
a renderer. If startup fails entirely, Framebolt shows an error dialog and prints the error to stderr.


# Using the editor
Framebolt is a frame-by-frame vector animation editor.

- **Canvas**: left drag uses the current tool; middle drag or Space + drag pans; the wheel zooms;
  right drag rotates the view. On touch screens one finger draws and two fingers pan, zoom and rotate.
- **Tools**: Brush (B), Eraser (E), Fill (G), Eyedropper (I), Lasso select (L), Move (V), Rotate (R),
  Scale (S), Rectangle (U), Ellipse (O). Shift constrains shapes/rotation and adds to selections.
  `[` / `]` change the brush size. A brush stroke that ends where it began becomes a fillable shape.
- **Timeline**: a dot is a keyframe (hollow = empty drawing), the bar after it is how long that drawing
  stays on screen. F6 new blank keyframe, Shift+F6 duplicate keyframe, F5 insert frame, `,` / `.` step,
  Enter play. Right-click the grid for more. Onion skin shows the previous (red) and next (green) keys.
- **Files**: projects save as `.framebolt` (JSON). File → Export Animation (Ctrl+E) renders MP4 (H.264),
  WebM (VP9) or a PNG sequence through GStreamer; formats whose plugins are missing are greyed out.
- **Styles**: Tactile is the default look; Modern is egui's own, flatter look. Switch with View → Style (Menu → Style
  on the touch layout), or start with one: `FRAMEBOLT_SKIN=modern cargo run`. Tactile lives in
  `crates/framebolt-egui/src/skin/tactile.rs`. Render both with
  `cargo run -p framebolt-egui --example skin_gallery -- docs/skins`. Add `SKIN_GALLERY_MOBILE=1` and a size
  (e.g. `tactile 844 390`) for the touch layout, `SKIN_GALLERY_SCROLL=X,Y,DY` to scroll the panel at (X, Y) first,
  `SKIN_GALLERY_DRAG=r,X0,Y0,X1,Y1` to drag first (`r` for the right button, which rotates the canvas), and
  `SKIN_GALLERY_PROPERTIES=1` to keep Properties open on a narrow touch screen, and
  `SKIN_GALLERY_SINGLE=tools|timeline|properties|none` for the one-panel layout. `SKIN_GALLERY_ONLY=timeline` (or
  `tools`, `properties`, `canvas`) renders just that panel at the given size, to check how it fits a shape. `SKIN_GALLERY_FLOAT=timeline` (or
  `tools`, `properties`) pops a panel out into a floating window, and `SKIN_GALLERY_SQUEEZE=left|top` docks the
  tools panel there as small as it goes. `SKIN_GALLERY_CLICK=X,Y` clicks a point. `SKIN_GALLERY_EXTRA=N` adds N plugin-style
  panels to the tools group (`SKIN_GALLERY_ACTIVE=K` puts its K-th tab in front).
- On desktop, a panel closes with the × on its tab (Modern) or the bolt with a faint × in its top-right corner
  (Tactile); View > Panels brings it back. The touch layouts show and hide panels with the top bar's buttons instead.
- **Panels** register a `PanelSpec` (id, title, icon, home side, minimum content size, closable, padded or flush
  body) and only draw their content. Everything around it (tabs, close button, ▾ overflow menu, frame, minimum
  size, touch-layout switchers) follows one set of rules in `crates/framebolt-egui/src/chrome.rs`, so a plugin's
  panel is handled exactly like a built-in one: names shorten, then become icons, then hide behind ▾ as a group
  narrows.
- Panels adapt to their shape: a timeline taller than wide becomes an exposure sheet (frames running down, a column
  per layer), Properties lays its sections out in columns when wide, and Tools balances and enlarges its grid.
- `FRAMEBOLT_UI=mobile cargo run` previews the touch layout on desktop.
- `FRAMEBOLT_UI=single cargo run` previews the experimental one-panel touch layout for tiny screens: the canvas plus one
  section (below it in portrait, beside it in landscape) whose switcher picks Tools, Timeline or Properties; picking the
  open one again folds the section. On a device, switch with Menu → Layout.

# Mobile

## Android
### Prerequisites
1. Ensure gstreamer is installed and on youor `PATH`
2. Ensure Java is installed and on your `PATH` (not sure what minimum version tbh)
3. Ensure Android SDK is installed and `ANDROID_HOME` environment variable points to its root
4. Ensure the following Android SDK components are installed to your Android SDK root:
- Latest `platform-tools`
- Latest `build-tools`
- `platforms;android-34`
- `ndk;25.2.9519653` and set `NDK_HOME` to point to it (usually a subfolder of the Android SDK root)
5. Install cargo-apk2 globally (handles building the app for Android)
```
cargo install cargo-apk2
```
6. Download the prebuilt Android compatible gstreamer libs
```
./scripts/android/download_gstreamer.sh
```
7. Stage the gstreamer libs to the correct file structure for the build
```
./scripts/android/stage_gstreamer.sh
```

### Build (debug)
Specify what architectures the apk will support by setting `package.metadata.android.build_targets` in `platforms/android/Cargo.toml` accordingly. Every included target will be included in the built apk.
```
# Specifies the array of targets to build for.
build_targets = [ 
    # "armv7-linux-androideabi", 
    "aarch64-linux-android", 
    # "i686-linux-android", 
    # "x86_64-linux-android" 
]
```
```
./scripts/android/build_debug.sh
```

### Run (debug)
1. Connect Android device via adb
2. 
```
./scripts/android/run.sh
```

### Build (release)
```
./scripts/android/build.sh
```

## iOS
Experimental. GStreamer is not linked on iOS yet (`framebolt-core` leaves it out there), so media features are unavailable.

### Prerequisites
1. macOS with Xcode (for the iOS SDK, `ibtool` and `actool`)
2. `rustup target add aarch64-apple-ios`

### Build an unsigned .ipa
```
cargo build --release -p framebolt-ios --target aarch64-apple-ios
./scripts/ios/package_ipa.sh aarch64-apple-ios
```
The .ipa lands in `dist/ios/`. It is unsigned: re-sign it or install it with a sideloading tool (AltStore, Sideloadly, xtool, ...).

`platforms/ios` also builds a static library exporting `start_rust_app()`, for hosting Framebolt from a Swift app (see `res/ios2`).




# Draft explanation of project structure:

- `.cargo/config.toml` - don't remember for sure, but I think I may have at one poiont determined that it was needed to build for Android, at least on my system. Maybe it's not needed for CI. I should probably test that at some point.

- `.github/workflows/build.yml` - the FATASS of a github action that builds Framebolt for every platform under the sun

- `assets` - holds things that should be packaged inside of the app

- `crates` - subprojects of Framebolt to make it easier to reason about things

- `crates/framebolt-canvas` - the heart of Framebolt. Handles everything related to rendering graphics to the canvas

- `crates/framebolt-document` - the animation document (layers, keyframes, vector shapes), editing operations and undo history. No UI or GPU code, so it is easy to test

- `crates/framebolt-core` - the brain of Framebolt. Holds all essential core state and functionality

- `crates/framebolt-egui` - the face of Framebolt. Holds all gui related code

- `crates/framebolt-gstreamer` - interface between `crates/media` and gstreamer

- `crates/framebolt-media` - takes media related queries and talks with other tools to make it happen. e.g. framebolt-core may request from `crates/media` that a video be rendered, and then `crates/media` will ask gstreamer to render it. This layer between gstreamer and the rest of framebolt could useful for if I ever need to switch out gstreamer or add other media related libraries

- `crates/framebolt-plugin-api` - defines a plugin api for Framebolt plugins to interface with

- `crates/framebolt-plugins` - default plugins to be baked into the app (e.g. basic drawing tools)

- `res` - resources needed when building Framebolt

- `scripts` - scripts to make building Framebolt easier (tested mostly for ci, but in theory most should work locally too)

- `src` - framebolt entry point code. for each platform, initialize eframe, egui, core, etc.