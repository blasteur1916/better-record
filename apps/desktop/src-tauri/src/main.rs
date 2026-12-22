//! Better Record: the desktop app (Phase 1, Windows).
//!
//! The web UI (React, `apps/desktop/src`) drives recording and playback
//! through typed commands (`ipc`); the preview is a native child window
//! rendered by `br-render` on the process's single GPU device (`viewport`).

// Release builds are GUI apps; debug builds keep the console for logs.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
// A binary: nothing is exported, `pub` only marks what modules share.
#![allow(unreachable_pub)]

#[cfg(windows)]
mod commands;
#[cfg(windows)]
mod dto;
#[cfg(windows)]
mod error;
#[cfg(windows)]
mod ipc;
#[cfg(windows)]
mod project;
#[cfg(windows)]
mod recording;
#[cfg(windows)]
mod sources;
#[cfg(windows)]
mod viewport;

#[cfg(windows)]
#[allow(
    clippy::exit,
    reason = "the exit code reports a failed start; tauri's context macro exits too"
)]
fn main() {
    use tauri::Manager;

    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info,wgpu_core=warn,wgpu_hal=warn,naga=warn".into()),
        )
        .init();
    if let Err(e) = br_platform::ensure_dpi_awareness() {
        tracing::warn!("DPI awareness: {e}");
    }

    let ipc = ipc::builder();
    let result = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(recording::Recorder::default())
        .invoke_handler(ipc.invoke_handler())
        .setup(move |app| {
            ipc.mount_events(app)?;
            let window = app
                .get_webview_window("main")
                .ok_or("the main window is missing from tauri.conf.json")?;
            let viewport = viewport::Viewport::attach(app.handle(), window.hwnd()?)?;
            app.manage(viewport);
            Ok(())
        })
        .on_window_event(|window, event| {
            // Closing the window while recording finishes the bundle cleanly
            // (bounded, see `RecordingSession::stop`) instead of leaving it
            // to crash recovery.
            if let tauri::WindowEvent::CloseRequested { .. } = event {
                let app = window.app_handle();
                let recorder = app.state::<recording::Recorder>();
                if recorder.is_recording()
                    && let Err(e) = recorder.stop(app)
                {
                    tracing::error!("stopping the recording on close: {e}");
                }
            }
        })
        .run(tauri::generate_context!());

    if let Err(e) = result {
        tracing::error!("application error: {e}");
        std::process::exit(1);
    }
}

#[cfg(not(windows))]
#[allow(clippy::exit, reason = "nothing to run on this OS yet")]
fn main() {
    // Phase 1 ships on Windows; the preview hosting is Win32-specific.
    std::process::exit(1);
}
