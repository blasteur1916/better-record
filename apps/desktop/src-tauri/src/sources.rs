//! Capture targets, as the source picker shows them.

use br_capture::CaptureTarget;
use br_core::{DisplayId, ErrorCode, WindowId};

use crate::dto::{DisplaySource, MicrophoneSource, SourceRef, Sources, WebcamSource, WindowSource};
use crate::error::AppError;

/// Displays (primary first) and capturable windows. Minimized windows are
/// left out: they have nothing to capture until restored. The app's own
/// windows are never listed (`br_platform::list_windows`).
pub fn list() -> Result<Sources, AppError> {
    let displays = br_platform::list_displays()?
        .into_iter()
        .map(|d| DisplaySource {
            id: d.id.as_str().to_owned(),
            name: d.name,
            width: d.bounds.width,
            height: d.bounds.height,
            scale_percent: whole(d.scale.get() * 100.0),
            refresh_hz: d.refresh_hz.map(whole),
            primary: d.is_primary,
        })
        .collect();
    let windows = br_platform::list_windows()?
        .into_iter()
        .filter_map(|w| {
            let bounds = w.bounds.filter(|_| !w.is_minimized)?;
            Some(WindowSource {
                id: w.id.to_string(),
                title: w.title,
                app: w.executable,
                width: bounds.width,
                height: bounds.height,
            })
        })
        .collect();
    Ok(Sources { displays, windows })
}

/// Rounded to the nearest whole number, within `u32`.
fn whole(v: f64) -> u32 {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "clamped to u32 first"
    )]
    let n = v.round().clamp(0.0, f64::from(u32::MAX)) as u32;
    n
}

pub fn target(source: &SourceRef) -> Result<CaptureTarget, AppError> {
    match source {
        SourceRef::Display { id } => Ok(CaptureTarget::Display(DisplayId::new(id.as_str()))),
        SourceRef::Window { id } => {
            let raw = id
                .strip_prefix("0x")
                .and_then(|hex| u64::from_str_radix(hex, 16).ok())
                .ok_or_else(|| AppError::new(ErrorCode::SourceNotFound, format!("invalid window id {id:?}")))?;
            Ok(CaptureTarget::Window(WindowId::from_raw(raw)))
        }
    }
}

pub fn microphones() -> Result<Vec<MicrophoneSource>, AppError> {
    Ok(br_audio::win::microphones()?
        .into_iter()
        .map(|m| MicrophoneSource {
            id: m.id,
            name: m.name,
            default: m.default,
        })
        .collect())
}

/// The webcams plugged in; this does not turn them on.
pub fn webcams() -> Result<Vec<WebcamSource>, AppError> {
    Ok(br_codec::mf::webcams()
        .map_err(br_engine::EngineError::from)?
        .into_iter()
        .map(|w| WebcamSource { id: w.id, name: w.name })
        .collect())
}
