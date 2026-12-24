#[cfg(not(target_os = "ios"))]
use framebolt_gstreamer::gstreamer_report;

pub fn dependency_report() -> String {
    let mut report = String::new();

    report.push_str("Framebolt dependency report\n\n");

    // Rust version
    report.push_str(&format!("Rustc: {}\n", rustc_version_runtime::version()));

    #[cfg(not(target_os = "ios"))]
    report.push_str(&gstreamer_report());
    #[cfg(target_os = "ios")]
    report.push_str("GStreamer: not available on iOS yet\n");

    // wasmtime
    report.push_str(&format!("wasmtime: {:?}\n", wasmtime::WasmFeatures::all()));

    report
}
