//! H.264 encoding with Media Foundation on the capture device.
//!
//! ```text
//! capture thread                         encoder thread (owns every MF object)
//! BGRA texture ──VideoProcessor──► NV12 surface (pool) ──slot index──► IMFTransform
//!                                         ▲                                │
//!                                         └── released when MF lets go ◄───┘
//! ```
//!
//! The capture side never waits: without a free NV12 surface the frame is
//! dropped and counted. Media Foundation objects are not `Send`, so they are
//! created and used on the encoder thread only.

mod aac;
mod convert;
mod decoder;
#[expect(non_snake_case, reason = "the names of COM methods")]
mod dshow;
mod encoder;
mod nvenc;
mod pool;
mod reader;
mod select;
mod webcam;

use std::mem::ManuallyDrop;
use std::sync::OnceLock;

use windows::Win32::Media::MediaFoundation::{MF_VERSION, MFSTARTUP_LITE, MFStartup};
use windows::Win32::System::Variant::{VARIANT, VARIANT_0, VARIANT_0_0, VARIANT_0_0_0, VT_UI4};

pub use aac::{AAC_FRAME, AAC_PRIMING, AacEncoder};
pub use convert::VideoConverter;
pub use decoder::{DecodedFrame, DecoderInfo, DecoderStats, MfH264Decoder};
pub use encoder::MfH264Encoder;
pub use reader::{Mp4VideoReader, ReaderStats};
pub use webcam::{PictureSource, Webcam, WebcamInfo, open_webcam, webcams};

use crate::CodecError;

/// Wraps a failed Win32 / COM call with the name of the operation.
fn win32(operation: &'static str) -> impl FnOnce(windows::core::Error) -> CodecError {
    move |source| CodecError::Win32 { operation, source }
}

/// Starts Media Foundation once per process. It is never shut down: other
/// components may use it until the process exits.
fn startup() -> Result<(), CodecError> {
    static STARTED: OnceLock<Result<(), String>> = OnceLock::new();
    // SAFETY: no preconditions; MFStartup is reference counted by the OS.
    let result = STARTED.get_or_init(|| unsafe { MFStartup(MF_VERSION, MFSTARTUP_LITE) }.map_err(|e| e.to_string()));
    result.clone().map_err(CodecError::WorkerStopped)
}

/// Two 32-bit values packed the way MF size and ratio attributes expect.
fn pack(high: u32, low: u32) -> u64 {
    (u64::from(high) << 32) | u64::from(low)
}

fn variant(vt: windows::Win32::System::Variant::VARENUM, value: VARIANT_0_0_0) -> VARIANT {
    VARIANT {
        Anonymous: VARIANT_0 {
            Anonymous: ManuallyDrop::new(VARIANT_0_0 {
                vt,
                wReserved1: 0,
                wReserved2: 0,
                wReserved3: 0,
                Anonymous: value,
            }),
        },
    }
}

fn variant_u32(v: u32) -> VARIANT {
    variant(VT_UI4, VARIANT_0_0_0 { ulVal: v })
}
