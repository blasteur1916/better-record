//! Shapes exchanged with the frontend. Generated into `src/ipc/bindings.ts`
//! (see `ipc::builder`).
//!
//! Numbers sent to the UI are integers: serde writes a non-finite `f64` as
//! `null`, so the bindings would type every float as `number | null`. Times
//! are whole milliseconds ([`ms`]). Floats only come in (CSS layout, seek).

use serde::{Deserialize, Serialize};
use specta::Type;
use tauri_specta::Event;

use br_core::MediaTime;

use crate::error::AppError;

/// Whole milliseconds, clamped to the range of `u32` (49 days).
pub fn ms(t: MediaTime) -> u32 {
    u32::try_from(t.as_nanos().max(0) / 1_000_000).unwrap_or(u32::MAX)
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DisplaySource {
    pub id: String,
    pub name: String,
    pub width: u32,
    pub height: u32,
    /// Display scale in percent (100, 125, 150...).
    pub scale_percent: u32,
    pub refresh_hz: Option<u32>,
    pub primary: bool,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct WindowSource {
    /// Window handle as `0x…`; valid only while the window exists.
    pub id: String,
    pub title: String,
    /// Executable file name, when the process can be queried.
    pub app: Option<String>,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Sources {
    pub displays: Vec<DisplaySource>,
    pub windows: Vec<WindowSource>,
}

/// What to record.
#[derive(Debug, Clone, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum SourceRef {
    Display { id: String },
    Window { id: String },
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RecordingStarted {
    /// The `.brec` bundle being written.
    pub bundle: String,
}

/// Sent about four times a second while recording.
#[derive(Debug, Clone, Serialize, Type, Event)]
#[serde(rename_all = "camelCase")]
pub struct RecordingProgress {
    pub elapsed_ms: u32,
    pub frames: u32,
    pub source_lost: bool,
}

/// Sent when a recording ends, whether stopped from the UI or because its
/// source went away or the pipeline failed.
#[derive(Debug, Clone, Serialize, Type, Event)]
#[serde(rename_all = "camelCase")]
pub struct RecordingFinished {
    pub bundle: String,
    pub duration_ms: u32,
    /// Frames dropped anywhere in the pipeline (capture or encoder).
    pub dropped_frames: u32,
    /// Set when the recording ended on an error; the bundle then holds what
    /// reached the disk, marked recovered.
    pub error: Option<AppError>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ProjectInfo {
    pub path: String,
    pub title: String,
    pub duration_ms: u32,
    pub width: u32,
    pub height: u32,
    /// The bundle was left recording by a crash and has just been repaired.
    pub recovered: bool,
    pub hardware_decoding: bool,
}

/// Playback position and state, sent on every change and about 15 times a
/// second while playing.
#[derive(Debug, Clone, Copy, Serialize, Type, Event)]
#[serde(rename_all = "camelCase")]
pub struct PlayerState {
    pub time_ms: u32,
    pub duration_ms: u32,
    pub playing: bool,
}

/// The preview failed in a way the UI should show (it keeps running and
/// retries when it can).
#[derive(Debug, Clone, Serialize, Type, Event)]
#[serde(rename_all = "camelCase")]
pub struct PreviewFault {
    pub error: AppError,
}

/// Where the native preview goes: distances in CSS pixels from each edge of
/// the window's client area, and whether it is shown at all.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ViewportLayout {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
    pub visible: bool,
}

impl ViewportLayout {
    const MAX: f64 = 16_384.0;

    pub fn validate(self) -> Result<Self, AppError> {
        let all = [self.left, self.top, self.right, self.bottom];
        if all.iter().all(|v| v.is_finite() && (0.0..=Self::MAX).contains(v)) {
            Ok(self)
        } else {
            Err(AppError::new(
                br_core::ErrorCode::Internal,
                format!("invalid viewport layout {self:?}"),
            ))
        }
    }
}
