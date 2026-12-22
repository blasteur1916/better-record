//! Commands the web UI calls. Anything that may block (file system, capture
//! set-up, decoding, a recording's bounded stop) runs on a worker thread, never
//! on the main thread, which also runs the window.

// Tauri hands command arguments over by value.
#![allow(clippy::needless_pass_by_value)]

use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::DialogExt;

use crate::dto::{PlayerState, ProjectInfo, RecordingFinished, RecordingStarted, SourceRef, Sources, ViewportLayout};
use crate::error::AppError;
use crate::recording::Recorder;
use crate::viewport::Viewport;

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T, AppError> + Send + 'static) -> Result<T, AppError> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| AppError::internal(e.to_string()))?
}

/// Displays and capturable windows.
#[tauri::command]
pub async fn list_sources() -> Result<Sources, AppError> {
    blocking(crate::sources::list).await
}

/// Starts recording `source` into a new bundle in the user's Videos folder.
#[tauri::command]
pub async fn start_recording(app: AppHandle, source: SourceRef) -> Result<RecordingStarted, AppError> {
    blocking(move || app.state::<Recorder>().start(&app, &source)).await
}

/// Stops the recording. `RecordingFinished` is also emitted.
#[tauri::command]
pub async fn stop_recording(app: AppHandle) -> Result<RecordingFinished, AppError> {
    blocking(move || app.state::<Recorder>().stop(&app)).await
}

#[tauri::command]
pub fn is_recording(app: AppHandle) -> bool {
    app.state::<Recorder>().is_recording()
}

/// Asks for a `.brec` bundle (a folder). `None` when cancelled.
#[tauri::command]
pub async fn pick_project(app: AppHandle) -> Result<Option<String>, AppError> {
    blocking(move || {
        let mut dialog = app.dialog().file().set_title("Open a recording");
        if let Ok(dir) = app.path().video_dir() {
            let recordings = dir.join("Better Record");
            dialog = dialog.set_directory(if recordings.is_dir() { recordings } else { dir });
        }
        Ok(dialog.blocking_pick_folder().map(|p| p.to_string()))
    })
    .await
}

/// Opens a bundle in the preview, repairing it first if a crash left it
/// recording.
#[tauri::command]
pub async fn open_project(app: AppHandle, path: String) -> Result<ProjectInfo, AppError> {
    blocking(move || {
        let project = crate::project::load(std::path::Path::new(&path))?;
        app.state::<Viewport>().shared().open(project)
    })
    .await
}

#[tauri::command]
pub fn close_project(app: AppHandle) {
    app.state::<Viewport>().shared().close();
}

#[tauri::command]
pub fn player_play(app: AppHandle) {
    app.state::<Viewport>().shared().play();
}

#[tauri::command]
pub fn player_pause(app: AppHandle) {
    app.state::<Viewport>().shared().pause();
}

/// Moves the playhead to `time_ms` (clamped to the video).
#[tauri::command]
pub fn player_seek(app: AppHandle, time_ms: f64) {
    app.state::<Viewport>().shared().seek(time_ms);
}

#[tauri::command]
pub fn player_state(app: AppHandle) -> PlayerState {
    app.state::<Viewport>().shared().state()
}

/// Where the native preview goes, and whether it is shown.
#[tauri::command]
pub fn set_viewport_layout(app: AppHandle, layout: ViewportLayout) -> Result<(), AppError> {
    app.state::<Viewport>().set_layout(&app, layout)
}
