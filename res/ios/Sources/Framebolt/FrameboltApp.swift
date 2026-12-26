import FrameboltFFI

/// The app's entry point: hand the main thread to the Rust app.
/// winit calls UIApplicationMain itself, so there is no SwiftUI or UIKit
/// app delegate here.
@main
enum FrameboltApp {
    static func main() {
        start_rust_app()
    }
}
