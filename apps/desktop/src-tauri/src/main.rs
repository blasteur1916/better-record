// Release builds are GUI apps; debug builds keep the console for logs.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(windows)]
fn main() {
    br_desktop::run();
}

#[cfg(not(windows))]
#[allow(clippy::exit, reason = "nothing to run on this OS yet")]
fn main() {
    // Phase 1 ships on Windows; the preview hosting is Win32-specific.
    std::process::exit(1);
}
