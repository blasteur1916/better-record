//! Orchestration: `RecordingSession`, `PlaybackSession` and `ExportJob`. Contains no
//! platform `cfg`.
//!
//! So far: the bundle lock ([`lock`]), crash recovery ([`recovery`]) and, on
//! Windows, the recording session, video playback and export (the `session`,
//! `playback` and `export` modules).

#[cfg(windows)]
pub mod export;
pub mod lock;
#[cfg(windows)]
pub mod playback;
pub mod recovery;
#[cfg(windows)]
pub mod session;
#[cfg(windows)]
mod video_file;
#[cfg(windows)]
pub mod webcam;

use std::path::{Path, PathBuf};

use br_core::ErrorCode;

pub use lock::{BundleLock, LockOutcome, LockOwner};
pub use recovery::{RecoveryReport, SegmentRecovery, recover};

#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum EngineError {
    #[error("{}: {source}", path.display())]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("the bundle is in use by another Better Record process{}", .0.as_ref().map(|o| format!(" (pid {}, since {})", o.pid, o.since)).unwrap_or_default())]
    Locked(Option<LockOwner>),
    #[error(transparent)]
    Project(#[from] br_project::ProjectError),
    #[error(transparent)]
    InputLog(#[from] br_project::input_log::InputLogError),
    #[error(transparent)]
    Audio(#[from] br_audio::AudioError),
    #[error(transparent)]
    Mux(#[from] br_mux::MuxError),
    #[error(transparent)]
    Platform(#[from] br_platform::PlatformError),
    #[error(transparent)]
    Gpu(#[from] br_gpu::GpuError),
    #[error(transparent)]
    Render(#[from] br_render::RenderError),
    #[cfg(windows)]
    #[error(transparent)]
    Capture(#[from] br_capture::CaptureError),
    #[cfg(windows)]
    #[error(transparent)]
    Codec(#[from] br_codec::CodecError),
    #[cfg(windows)]
    #[error(transparent)]
    Input(#[from] br_input::InputError),
    #[error("internal error: {0}")]
    Internal(String),
}

impl EngineError {
    pub(crate) fn io(path: &Path, source: std::io::Error) -> Self {
        Self::Io {
            path: path.to_path_buf(),
            source,
        }
    }

    pub fn code(&self) -> ErrorCode {
        match self {
            Self::Io { .. } => ErrorCode::Io,
            Self::Locked(_) => ErrorCode::PermissionDenied,
            Self::Project(e) => e.code(),
            Self::InputLog(_) => ErrorCode::InvalidData,
            Self::Audio(e) => e.code(),
            Self::Mux(e) => e.code(),
            Self::Platform(e) => e.code(),
            Self::Gpu(e) => e.code(),
            Self::Render(e) => e.code(),
            #[cfg(windows)]
            Self::Capture(e) => e.code(),
            #[cfg(windows)]
            Self::Codec(e) => e.code(),
            #[cfg(windows)]
            Self::Input(e) => e.code(),
            Self::Internal(_) => ErrorCode::Internal,
        }
    }
}
