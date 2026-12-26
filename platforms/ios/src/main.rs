// The standalone iOS executable that CI packages with scripts/ios/package_ipa.sh.
// The xtool host app in res/ios uses the static library instead.

#[cfg(target_os = "ios")]
fn main() -> Result<(), eframe::Error> {
    framebolt_ios::run()
}

#[cfg(not(target_os = "ios"))]
fn main() {
    eprintln!("framebolt-ios only runs on iOS; use `cargo run` for the desktop app.");
    std::process::exit(1);
}
