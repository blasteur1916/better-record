use std::convert::Infallible;
use std::path::PathBuf;

pub use br_capture::x11::CaptureInfo;
pub(crate) use br_capture::x11::{Frame, X11Capture as Capture};
use br_capture::{CaptureError, CaptureOptions, frame_interval};
use br_codec::EncoderConfig;
pub(crate) use br_codec::openh264::OpenH264Encoder as Encoder;
use br_core::{MonoTime, MonotonicClock, PhysicalSize};
pub(crate) use br_input::x11::InputRecorder;
use br_platform::{DisplayInfo, SystemClock};

use super::{Prepared, sustained_fps};
use crate::EngineError;
use crate::session::RecordingConfig;

/// There is no choice of graphics card yet: encoding is on the processor.
pub type Adapter = Infallible;

pub(crate) fn prepare(config: &RecordingConfig, display: Option<&DisplayInfo>) -> Result<Prepared, EngineError> {
    let refresh = display.and_then(|d| d.refresh_hz);
    let open = |fps: u32| -> Result<Prepared, EngineError> {
        let interval = frame_interval(refresh, Some(fps));
        let capture = Capture::prepare(&CaptureOptions {
            target: config.target.clone(),
            frame_interval: interval,
        })?;
        let encoder_config = EncoderConfig {
            preference: config.encoder,
            ..EncoderConfig::new(capture.info().initial_size, fps)
        };
        // Created before the origin: its start-up time is not part of the recording.
        let encoder = Encoder::new(&encoder_config, SystemClock.now())?;
        Ok(Prepared {
            capture,
            encoder,
            interval,
            fps,
        })
    };
    let prepared = open(config.fps)?;
    let cores = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    let sustained = sustained_fps(config.fps, prepared.encoder.info(), cores);
    if sustained < config.fps {
        tracing::info!("{cores} logical processors: {sustained} images per second");
        drop(prepared);
        return open(sustained);
    }
    Ok(prepared)
}

/// Never waits: a busy encoder drops the frame and counts it.
pub(crate) fn encode(encoder: &mut Encoder, frame: &Frame, pts: MonoTime) -> Result<(), EngineError> {
    encoder.encode(frame.pixels(), frame.stride(), frame.content_size, pts)?;
    Ok(())
}

/// Read from the first keyframe instead.
pub(crate) fn avcc(_: &Encoder) -> Option<Vec<u8>> {
    None
}

/// The webcam is not recorded on Linux yet: there is never one of these.
pub(crate) struct WebcamRecorder(Infallible);

pub(crate) struct WebcamTrack {
    pub(crate) size: PhysicalSize,
    pub(crate) fps: u32,
}

impl WebcamRecorder {
    pub(crate) fn prepare(_: &str, _: PathBuf) -> Result<(Self, WebcamTrack), EngineError> {
        Err(CaptureError::Unsupported("webcams on Linux, for now").into())
    }

    pub(crate) fn begin(&self, _: MonoTime) {
        match self.0 {}
    }

    pub(crate) fn set_paused(&self, _: bool) {
        match self.0 {}
    }

    pub(crate) fn is_lost(&self) -> bool {
        match self.0 {}
    }

    pub(crate) fn stop(self) -> Result<(), EngineError> {
        match self.0 {}
    }
}
