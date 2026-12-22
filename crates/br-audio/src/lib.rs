//! Sound: recording the computer and the microphone on separate tracks,
//! mixing them along the edited video, and playing the mix.
//!
//! Recorded tracks are 16-bit WAV files aligned with their segment: sample
//! `n` is at `n / SAMPLE_RATE` seconds from the segment origin, whatever the
//! device did meanwhile (silence, clock drift, unplugging). Everything after
//! that only deals with positions.

pub mod align;
pub mod mix;
pub mod program;
pub mod resample;
mod stretch;
mod voice;
pub mod wav;
#[cfg(windows)]
pub mod win;

use std::path::{Path, PathBuf};

use br_core::{ErrorCode, MediaTime};

/// Of every track, and of the mix.
pub const SAMPLE_RATE: u32 = 48_000;

/// The sample at `time`.
pub fn frame_of(time: MediaTime) -> i64 {
    let frame = (i128::from(time.as_nanos()) * i128::from(SAMPLE_RATE)).div_euclid(1_000_000_000);
    i64::try_from(frame).unwrap_or(i64::MAX)
}

/// A number of samples, to compute with positions.
pub(crate) fn signed(samples: usize) -> i64 {
    i64::try_from(samples).unwrap_or(i64::MAX)
}

#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum AudioError {
    #[error("{}: {source}", path.display())]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("{} is not a sound file this app can read", .0.display())]
    Format(PathBuf),
    #[error("there is no {0}")]
    NoDevice(&'static str),
    #[error(
        "Windows does not let the app use the microphone. Allow desktop apps in Settings > Privacy & security > Microphone"
    )]
    MicrophoneDenied,
    #[cfg(windows)]
    #[error("{operation} failed: {source}")]
    Win32 {
        operation: &'static str,
        #[source]
        source: windows::core::Error,
    },
    #[error("internal error: {0}")]
    Internal(String),
}

impl AudioError {
    pub(crate) fn io(path: &Path) -> impl FnOnce(std::io::Error) -> Self {
        let path = path.to_path_buf();
        move |source| Self::Io { path, source }
    }

    pub fn code(&self) -> ErrorCode {
        match self {
            Self::Io { .. } => ErrorCode::Io,
            Self::Format(_) => ErrorCode::InvalidData,
            Self::NoDevice(_) => ErrorCode::SourceNotFound,
            Self::MicrophoneDenied => ErrorCode::PermissionDenied,
            #[cfg(windows)]
            Self::Win32 { .. } => ErrorCode::Os,
            Self::Internal(_) => ErrorCode::Internal,
        }
    }
}
