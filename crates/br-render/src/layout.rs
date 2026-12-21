//! Where the video sits on the canvas.

use br_core::PhysicalSize;
use br_project::schema::Frame;

/// A rectangle in canvas pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Layout {
    pub canvas: PhysicalSize,
    pub video: PhysicalSize,
    /// The video's rectangle on the canvas.
    pub content: Rect,
    /// Corner radius, shadow blur (Gaussian sigma) and offset, canvas pixels.
    pub corner_radius: f64,
    pub shadow_sigma: f64,
    pub shadow_offset_y: f64,
    pub shadow_opacity: f64,
}

impl Layout {
    /// The video fitted inside the canvas minus the frame's padding, centred.
    /// Lengths of `frame` are fractions of the canvas's shorter side.
    pub fn new(canvas: PhysicalSize, video: PhysicalSize, frame: &Frame) -> Self {
        let (cw, ch) = (f64::from(canvas.width), f64::from(canvas.height));
        let (vw, vh) = (f64::from(video.width.max(1)), f64::from(video.height.max(1)));
        let short = cw.min(ch);
        let padding = (frame.padding.max(0.0) * short).min(short / 2.0);
        let scale = ((cw - 2.0 * padding) / vw).min((ch - 2.0 * padding) / vh).max(0.0);
        let (width, height) = (vw * scale, vh * scale);
        let content = Rect {
            x: (cw - width) / 2.0,
            y: (ch - height) / 2.0,
            width,
            height,
        };
        Self {
            canvas,
            video,
            content,
            corner_radius: (frame.corner_radius.max(0.0) * short).min(width.min(height) / 2.0),
            shadow_sigma: frame.shadow.sigma.max(0.0) * short,
            shadow_offset_y: frame.shadow.offset_y * short,
            shadow_opacity: frame.shadow.opacity.clamp(0.0, 1.0),
        }
    }

    /// Canvas pixels per video pixel.
    pub fn scale(&self) -> f64 {
        self.content.width / f64::from(self.video.width.max(1))
    }

    /// A video position (encoded pixels, continuous) on the canvas.
    pub fn video_to_canvas(&self, x: f64, y: f64) -> (f64, f64) {
        let s = self.scale();
        (self.content.x + x * s, self.content.y + y * s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(padding: f64, corner_radius: f64) -> Frame {
        Frame {
            padding,
            corner_radius,
            ..Frame::default()
        }
    }

    #[test]
    fn no_padding_is_one_to_one() {
        let l = Layout::new(
            PhysicalSize::new(640, 360),
            PhysicalSize::new(640, 360),
            &frame(0.0, 0.0),
        );
        assert_eq!(
            l.content,
            Rect {
                x: 0.0,
                y: 0.0,
                width: 640.0,
                height: 360.0
            }
        );
        assert_eq!(l.video_to_canvas(12.5, 3.0), (12.5, 3.0));
    }

    #[test]
    fn padding_and_fit_on_a_portrait_canvas() {
        // 1080x1920 canvas, 5 % padding (54 px), 16:9 video: fitted to the width.
        let l = Layout::new(
            PhysicalSize::new(1080, 1920),
            PhysicalSize::new(1920, 1080),
            &frame(0.05, 0.02),
        );
        assert!((l.content.width - 972.0).abs() < 1e-9);
        assert!((l.content.x - 54.0).abs() < 1e-9);
        assert!((l.content.y - (1920.0 - 546.75) / 2.0).abs() < 1e-9);
        assert!((l.scale() - 972.0 / 1920.0).abs() < 1e-12);
        assert!((l.corner_radius - 21.6).abs() < 1e-9);
    }
}
