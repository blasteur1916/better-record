//! Thin OS layer: monotonic clock (QPC, mach, CLOCK_MONOTONIC), DPI handling,
//! enumeration of displays and windows, and OS permission checks.
//!
//! Every geometry returned here is in physical pixels of the virtual desktop,
//! whatever the DPI awareness of the calling process.

use br_core::{DisplayId, ErrorCode, PhysicalRect, ScaleFactor, WindowId};
use serde::Serialize;

#[cfg(windows)]
mod win;
#[cfg(windows)]
pub use win::qpc;

/// Native handles for other Windows backends of this workspace.
#[cfg(windows)]
pub mod win32 {
    pub use crate::win::displays::{display_geometry, monitor_handle, scale_at};
    pub use crate::win::windows::window_geometry;
}

#[cfg(unix)]
mod unix;

/// The process-wide monotonic clock that every producer timestamps against.
///
/// - Windows: `QueryPerformanceCounter`, the base of WGC `SystemRelativeTime`.
/// - macOS: `CLOCK_UPTIME_RAW`, the host time of `CMSampleBuffer` and `CGEvent`.
/// - Linux: `CLOCK_MONOTONIC`, the clock of PipeWire buffer timestamps.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemClock;

impl br_core::MonotonicClock for SystemClock {
    fn now(&self) -> br_core::MonoTime {
        #[cfg(windows)]
        return win::clock::now();
        #[cfg(unix)]
        return unix::clock::now();
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClockInfo {
    pub source: &'static str,
    /// Tick frequency of the underlying counter.
    pub frequency_hz: u64,
}

pub fn clock_info() -> ClockInfo {
    #[cfg(windows)]
    return win::clock::info();
    #[cfg(unix)]
    return unix::clock::info();
}

/// DPI awareness of the process (Windows). Other OSes always report physical
/// pixels to us and return [`DpiAwareness::NotApplicable`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DpiAwareness {
    PerMonitorV2,
    PerMonitor,
    System,
    Unaware,
    NotApplicable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DpiStatus {
    pub awareness: DpiAwareness,
    /// False when the awareness was already in place at startup, which is the
    /// expected case: it comes from the application manifest.
    pub changed_at_runtime: bool,
}

/// Makes the process per-monitor DPI aware (v2) if it is not already.
///
/// Call once at startup, before any window or capture is created. Without it,
/// Windows virtualizes coordinates on scaled monitors and the cursor drifts.
pub fn ensure_dpi_awareness() -> Result<DpiStatus, PlatformError> {
    #[cfg(windows)]
    return win::dpi::ensure_per_monitor_v2();
    #[cfg(unix)]
    return Ok(DpiStatus {
        awareness: DpiAwareness::NotApplicable,
        changed_at_runtime: false,
    });
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DisplayInfo {
    pub id: DisplayId,
    /// Human-readable name ("DELL U2723QE", "Built-in display").
    pub name: String,
    pub bounds: PhysicalRect,
    /// `bounds` minus the taskbar and docked bars.
    pub work_area: PhysicalRect,
    pub scale: ScaleFactor,
    pub refresh_hz: Option<f64>,
    pub is_primary: bool,
    pub is_internal: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowInfo {
    pub id: WindowId,
    pub title: String,
    pub process_id: u32,
    /// Executable file name, if the process can be queried (elevated processes cannot).
    pub executable: Option<String>,
    /// Visible frame, without the invisible resize borders of Windows 10/11.
    /// `None` while minimized: the window then has no on-screen geometry.
    pub bounds: Option<PhysicalRect>,
    /// Display holding the largest part of the window.
    pub display: Option<DisplayId>,
    pub is_minimized: bool,
}

/// Active displays, primary first, then left to right and top to bottom.
pub fn list_displays() -> Result<Vec<DisplayInfo>, PlatformError> {
    #[cfg(windows)]
    return win::displays::list();
    #[cfg(unix)]
    return Err(PlatformError::Unsupported("display enumeration on this OS (Phase 2)"));
}

/// Windows a user could pick for capture, front to back. Excludes this
/// process's own windows, tool windows, cloaked windows (other virtual
/// desktops, suspended UWP apps) and windows without a title.
pub fn list_windows() -> Result<Vec<WindowInfo>, PlatformError> {
    #[cfg(windows)]
    return win::windows::list();
    #[cfg(unix)]
    return Err(PlatformError::Unsupported("window enumeration on this OS (Phase 2)"));
}

#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum PlatformError {
    #[error("not supported: {0}")]
    Unsupported(&'static str),
    #[error("display {0} is not connected")]
    DisplayNotFound(DisplayId),
    #[error("could not enable per-monitor DPI awareness (current: {0:?})")]
    DpiAwarenessUnavailable(DpiAwareness),
    #[cfg(windows)]
    #[error("{operation} failed: {source}")]
    Win32 {
        operation: &'static str,
        #[source]
        source: windows::core::Error,
    },
}

impl PlatformError {
    pub fn code(&self) -> ErrorCode {
        match self {
            Self::Unsupported(_) | Self::DpiAwarenessUnavailable(_) => ErrorCode::Unsupported,
            Self::DisplayNotFound(_) => ErrorCode::SourceNotFound,
            #[cfg(windows)]
            Self::Win32 { .. } => ErrorCode::Os,
        }
    }
}
