//! Better Record: the desktop app (Phase 1, Windows).
//!
//! The web UI (React, `apps/desktop/src`) drives recording, the library and
//! playback through typed commands (`ipc`); the preview is a native child
//! window rendered by `br-render` on the process's single GPU device
//! (`viewport`). The binary only calls [`run`]; the modules are a library so
//! that integration tests can exercise them without a window.

#![cfg(windows)]

pub mod appearance;
pub mod commands;
pub mod countdown;
pub mod dto;
pub mod editing;
pub mod error;
pub mod events;
pub mod export;
pub mod ipc;
pub mod library;
pub mod picture;
pub mod project;
pub mod recording;
pub mod sources;
pub mod thumbnail;
pub mod viewport;
pub mod zooms;

/// Scene changes are written once they pause for this long.
const SAVE_AFTER: std::time::Duration = std::time::Duration::from_millis(400);

/// Runs the app until its window closes.
#[allow(
    clippy::exit,
    reason = "the exit code reports a failed start; tauri's context macro exits too"
)]
pub fn run() {
    use tauri::Manager;
    use tauri_specta::Event;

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
        .manage(export::Exporter::default())
        .manage(countdown::Countdown::default())
        .invoke_handler(ipc.invoke_handler())
        .setup(move |app| {
            ipc.mount_events(app)?;
            let window = app
                .get_webview_window("main")
                .ok_or("the main window is missing from tauri.conf.json")?;
            let viewport = viewport::Viewport::attach(app.handle(), window.hwnd()?)?;
            app.manage(viewport);
            let handle = app.handle().clone();
            app.manage(appearance::Saver::spawn(SAVE_AFTER, move |error| {
                if let Err(e) = (dto::SaveFailed { error }).emit(&handle) {
                    tracing::warn!("could not report a failed save: {e}");
                }
            })?);
            Ok(())
        })
        .on_window_event(|window, event| {
            // Closing the window while recording finishes the bundle cleanly
            // (bounded, see `RecordingSession::stop`) instead of leaving it
            // to crash recovery.
            if window.label() == "main"
                && let tauri::WindowEvent::CloseRequested { .. } = event
            {
                let app = window.app_handle();
                app.state::<countdown::Countdown>().cancel();
                let recorder = app.state::<recording::Recorder>();
                if recorder.is_recording()
                    && let Err(e) = recorder.stop(app)
                {
                    tracing::error!("stopping the recording on close: {e}");
                }
                app.state::<export::Exporter>().stop();
                if let Err(e) = app.state::<appearance::Saver>().flush() {
                    tracing::error!("saving the project on close: {e}");
                }
            }
        })
        .run(tauri::generate_context!());

    if let Err(e) = result {
        tracing::error!("application error: {e}");
        std::process::exit(1);
    }
}
