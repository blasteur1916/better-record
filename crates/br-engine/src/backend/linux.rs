pub use br_capture::linux::CaptureInfo;
pub(crate) use br_capture::linux::{Frame, LinuxCapture as Capture};
pub(crate) use br_codec::openh264::OpenH264Encoder as Encoder;
use br_codec::webcam::Image;
use br_core::{MonoTime, PhysicalSize};

use crate::EngineError;

/// Never waits: a busy encoder drops the frame and counts it.
pub(crate) fn encode(encoder: &mut Encoder, frame: &Frame, pts: MonoTime) -> Result<(), EngineError> {
    encoder.encode(frame.pixels(), frame.stride(), frame.content_size, pts)?;
    Ok(())
}

pub(crate) fn encode_image(
    encoder: &mut Encoder,
    image: &Image,
    size: PhysicalSize,
    pts: MonoTime,
) -> Result<(), EngineError> {
    encoder.encode(image, size.width as usize * 4, size, pts)?;
    Ok(())
}
