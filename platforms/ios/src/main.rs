// The iOS app executable. scripts/ios/package_ipa.sh wraps it in framebolt.app.

#[cfg(target_os = "ios")]
fn main() -> Result<(), eframe::Error> {
    framebolt_ios::run()
}

#[cfg(not(target_os = "ios"))]
fn main() {
    eprintln!("framebolt-ios only runs on iOS; use `cargo run` for the desktop app.");
    std::process::exit(1);
}
