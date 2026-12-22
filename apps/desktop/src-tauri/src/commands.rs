//! Commands the web UI calls. Anything that may block (file system, capture
//! set-up, decoding, a recording's bounded stop) runs on a worker thread, never
//! on the main thread, which also runs the window.

// Tauri hands command arguments over by value.
#![allow(clippy::needless_pass_by_value)]

use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::DialogExt;

use crate::appearance::Saver;
use crate::dto::{
    Appearance, Filmstrip, Library, PlayerState, ProjectInfo, RecordingFinished, RecordingStarted, SceneAssets,
    SourceRef, Sources, ViewportLayout, ZoomBlock,
};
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

/// The recordings in the recordings folder, newest first.
#[tauri::command]
pub async fn list_projects(app: AppHandle) -> Result<Library, AppError> {
    blocking(move || {
        let folder = crate::library::recordings_dir(&app)?;
        Ok(Library {
            projects: crate::library::list(&folder)?,
            folder: folder.display().to_string(),
        })
    })
    .await
}

/// A thumbnail of the recording, as a `data:` URL (cached after the first call).
#[tauri::command]
pub async fn project_thumbnail(app: AppHandle, path: String) -> Result<String, AppError> {
    blocking(move || crate::thumbnail::data_url(std::path::Path::new(&path), &crate::thumbnail::cache_dir(&app)?)).await
}

/// Renames a recording; returns its new path.
#[tauri::command]
pub async fn rename_project(path: String, title: String) -> Result<String, AppError> {
    blocking(move || crate::library::rename(std::path::Path::new(&path), &title).map(|p| p.display().to_string())).await
}

/// Moves a recording to the Recycle Bin.
#[tauri::command]
pub async fn delete_project(path: String) -> Result<(), AppError> {
    blocking(move || crate::library::delete(std::path::Path::new(&path))).await
}

/// Shows the bundle in File Explorer.
#[tauri::command]
pub fn reveal_in_folder(path: String) -> Result<(), AppError> {
    crate::library::reveal(std::path::Path::new(&path))
}

/// Opens a bundle in the preview, repairing it first if a crash left it
/// recording.
#[tauri::command]
pub async fn open_project(app: AppHandle, path: String) -> Result<ProjectInfo, AppError> {
    blocking(move || {
        // The same project may be opened again (the page was reloaded):
        // release it, and write its last change, before reading it.
        app.state::<Viewport>().shared().close_and_wait()?;
        app.state::<Saver>().flush()?;
        let project = crate::project::load(std::path::Path::new(&path))?;
        app.state::<Viewport>().shared().open(project)
    })
    .await
}

#[tauri::command]
pub fn close_project(app: AppHandle) {
    app.state::<Viewport>().shared().close();
}

/// Changes the scene of the open project: shown at the next frame, saved
/// shortly after the last change.
#[tauri::command]
pub fn set_appearance(app: AppHandle, appearance: Appearance) -> Result<(), AppError> {
    let (root, edit) = app.state::<Viewport>().shared().set_appearance(&appearance)?;
    app.state::<Saver>().save(root, edit)
}

/// Replaces the zooms of the open project (in time order); saved like the
/// scene.
#[tauri::command]
pub fn set_zooms(app: AppHandle, zooms: Vec<ZoomBlock>) -> Result<(), AppError> {
    let (root, edit) = app.state::<Viewport>().shared().set_zooms(&zooms)?;
    app.state::<Saver>().save(root, edit)
}

/// Makes zooms from the clicks again, keeping the user's own.
#[tauri::command]
pub fn suggest_zooms(app: AppHandle) -> Result<Vec<ZoomBlock>, AppError> {
    let (root, edit, zooms) = app.state::<Viewport>().shared().suggest_zooms()?;
    app.state::<Saver>().save(root, edit)?;
    Ok(zooms)
}

/// The wallpapers and cursors to choose from.
#[tauri::command]
pub async fn scene_assets() -> Result<SceneAssets, AppError> {
    blocking(crate::appearance::scene_assets).await
}

/// Frames of the open project for the timeline (cached after the first call).
#[tauri::command]
pub async fn project_filmstrip(app: AppHandle) -> Result<Filmstrip, AppError> {
    blocking(move || {
        let root = app.state::<Viewport>().shared().open_root()?;
        crate::thumbnail::filmstrip(&root, &crate::thumbnail::cache_dir(&app)?)
    })
    .await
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
