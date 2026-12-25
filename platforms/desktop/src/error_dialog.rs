//! A last-resort native error dialog for startup failures, so that launching
//! from Finder / Explorer / a desktop launcher doesn't fail silently.
//!
//! Uses tools that are always present on each OS (osascript on macOS,
//! MessageBoxW on Windows) and zenity/kdialog on Linux when installed. Any
//! failure here is ignored: the error has already been printed to stderr.

#[cfg(target_os = "macos")]
pub fn show(title: &str, message: &str) {
    // Pass the text as arguments rather than splicing it into the script.
    let _ = std::process::Command::new("osascript")
        .args([
            "-e",
            "on run argv",
            "-e",
            "display alert (item 1 of argv) message (item 2 of argv) as critical",
            "-e",
            "end run",
            title,
            message,
        ])
        .status();
}

#[cfg(target_os = "windows")]
pub fn show(title: &str, message: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    let title = wide(title);
    let message = wide(message);

    // SAFETY: both pointers are valid, NUL-terminated UTF-16 strings that
    // outlive the call; a null owner window is allowed.
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            message.as_ptr(),
            title.as_ptr(),
            MB_OK | MB_ICONERROR,
        );
    }
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub fn show(title: &str, message: &str) {
    use std::process::{Command, Stdio};

    let attempts: [(&str, Vec<&str>); 2] = [
        ("zenity", vec!["--error", "--title", title, "--text", message]),
        ("kdialog", vec!["--title", title, "--error", message]),
    ];

    for (program, args) in attempts {
        let shown = Command::new(program)
            .args(args)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|status| status.success());

        if shown {
            return;
        }
    }
}
