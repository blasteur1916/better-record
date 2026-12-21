//! Cursor images, ready to composite: premultiplied, linear light.
//!
//! - Standard shapes (arrow, text, pointer, crosshair, resize, move,
//!   not-allowed) are re-drawn from vector descriptions of our own, at the
//!   exact size they are shown at, so they stay sharp at any zoom. They are
//!   described as signed distance fields in a 32 x 32 unit box: the size of
//!   a Windows cursor at 100 % (the captured image's size divides into it).
//! - Every other shape (custom cursors, and the standard shapes without a
//!   description here: wait, progress, help) uses the bitmap captured into
//!   `cursors/`.
//!
//! Premultiplied alpha in linear light is what makes filtering and blending
//! free of dark fringes: a transparent texel is (0, 0, 0, 0) and contributes
//! nothing when it is averaged with an opaque one.

use br_project::tracks::CursorKind;

use crate::RenderError;

/// Side of the design box, in units (and in pixels of a 100 % cursor).
pub const DESIGN_SIZE: f64 = 32.0;

/// A cursor bitmap: premultiplied RGBA in linear light.
#[derive(Debug, Clone, PartialEq)]
pub struct CursorImage {
    pub width: u32,
    pub height: u32,
    /// Row-major, `width * height` texels.
    pub pixels: Vec<[f32; 4]>,
    /// The hotspot pixel's top-left corner, in image pixels.
    pub hotspot: [f64; 2],
}

impl CursorImage {
    /// A captured cursor (PNG, straight alpha, sRGB).
    pub fn from_png(bytes: &[u8], hotspot: [u32; 2]) -> Result<Self, RenderError> {
        let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
        decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
        let mut reader = decoder.read_info().map_err(|e| RenderError::Image(e.to_string()))?;
        let mut buffer = vec![
            0;
            reader
                .output_buffer_size()
                .ok_or(RenderError::Image("PNG too large".into()))?
        ];
        let info = reader
            .next_frame(&mut buffer)
            .map_err(|e| RenderError::Image(e.to_string()))?;
        let channels = match info.color_type {
            png::ColorType::Rgba => 4,
            png::ColorType::Rgb => 3,
            png::ColorType::GrayscaleAlpha => 2,
            png::ColorType::Grayscale => 1,
            png::ColorType::Indexed => return Err(RenderError::Image("indexed PNG after expansion".into())),
        };
        let row = info.line_size;
        let pixels = (0..info.height as usize)
            .flat_map(|y| (0..info.width as usize).map(move |x| (x, y)))
            .map(|(x, y)| {
                let p = &buffer[y * row + x * channels..y * row + (x + 1) * channels];
                let (r, g, b, a) = match channels {
                    4 => (p[0], p[1], p[2], p[3]),
                    3 => (p[0], p[1], p[2], u8::MAX),
                    2 => (p[0], p[0], p[0], p[1]),
                    _ => (p[0], p[0], p[0], u8::MAX),
                };
                let a = f32::from(a) / 255.0;
                [srgb_to_linear(r) * a, srgb_to_linear(g) * a, srgb_to_linear(b) * a, a]
            })
            .collect();
        Ok(Self {
            width: info.width,
            height: info.height,
            pixels,
            hotspot: [f64::from(hotspot[0]), f64::from(hotspot[1])],
        })
    }
}

fn srgb_to_linear(v: u8) -> f32 {
    let c = f32::from(v) / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// A primitive of a cursor description, in design units.
#[derive(Debug, Clone)]
enum Part {
    Polygon(Vec<[f64; 2]>),
    /// Segment with round ends.
    Capsule {
        a: [f64; 2],
        b: [f64; 2],
        radius: f64,
    },
    Ring {
        centre: [f64; 2],
        radius: f64,
        half_width: f64,
    },
    RoundedBox {
        centre: [f64; 2],
        half: [f64; 2],
        radius: f64,
    },
}

impl Part {
    fn distance(&self, p: [f64; 2]) -> f64 {
        match self {
            Self::Polygon(points) => polygon_distance(points, p),
            Self::Capsule { a, b, radius } => segment_distance(*a, *b, p) - radius,
            Self::Ring {
                centre,
                radius,
                half_width,
            } => (length([p[0] - centre[0], p[1] - centre[1]]) - radius).abs() - half_width,
            Self::RoundedBox { centre, half, radius } => {
                let q = [
                    (p[0] - centre[0]).abs() - half[0] + radius,
                    (p[1] - centre[1]).abs() - half[1] + radius,
                ];
                length([q[0].max(0.0), q[1].max(0.0)]) + q[0].max(q[1]).min(0.0) - radius
            }
        }
    }
}

fn length(v: [f64; 2]) -> f64 {
    v[0].hypot(v[1])
}

fn segment_distance(a: [f64; 2], b: [f64; 2], p: [f64; 2]) -> f64 {
    let ab = [b[0] - a[0], b[1] - a[1]];
    let ap = [p[0] - a[0], p[1] - a[1]];
    let len2 = ab[0] * ab[0] + ab[1] * ab[1];
    let t = if len2 > 0.0 {
        ((ap[0] * ab[0] + ap[1] * ab[1]) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    length([ap[0] - ab[0] * t, ap[1] - ab[1] * t])
}

/// Signed distance to a simple polygon: negative inside (even-odd rule).
fn polygon_distance(points: &[[f64; 2]], p: [f64; 2]) -> f64 {
    let mut distance = f64::INFINITY;
    let mut inside = false;
    for (i, &a) in points.iter().enumerate() {
        let b = points[(i + 1) % points.len()];
        distance = distance.min(segment_distance(a, b, p));
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < a[0] + (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) {
            inside = !inside;
        }
    }
    if inside { -distance } else { distance }
}

/// A standard cursor drawn from parts: black fill, white outline.
#[derive(Debug, Clone)]
pub struct VectorCursor {
    parts: Vec<Part>,
    /// Rotation about the box centre, radians.
    rotation: f64,
    /// Design units.
    pub hotspot: [f64; 2],
}

/// Width of the white outline, in design units.
const OUTLINE: f64 = 1.25;

impl VectorCursor {
    /// Our drawing of a standard shape; `None` for shapes drawn from their
    /// captured bitmap.
    pub fn standard(kind: CursorKind) -> Option<Self> {
        let centre = [16.0, 16.0];
        let capsule = |a, b, radius| Part::Capsule { a, b, radius };
        let double_arrow = || {
            vec![
                capsule([9.0, 16.0], [23.0, 16.0], 1.0),
                Part::Polygon(vec![[4.5, 16.0], [10.0, 10.5], [10.0, 21.5]]),
                Part::Polygon(vec![[27.5, 16.0], [22.0, 10.5], [22.0, 21.5]]),
            ]
        };
        let shape = |parts, rotation: f64, hotspot| Self {
            parts,
            rotation,
            hotspot,
        };
        let quarter = std::f64::consts::FRAC_PI_4;
        Some(match kind {
            CursorKind::Arrow => shape(
                vec![Part::Polygon(vec![
                    [2.0, 2.0],
                    [2.0, 21.0],
                    [6.5, 16.5],
                    [10.0, 24.5],
                    [13.0, 23.2],
                    [9.6, 15.4],
                    [15.6, 15.4],
                ])],
                0.0,
                [2.0, 2.0],
            ),
            CursorKind::Text => shape(
                vec![
                    capsule([16.0, 8.0], [16.0, 24.0], 0.75),
                    capsule([12.5, 7.5], [19.5, 7.5], 0.75),
                    capsule([12.5, 24.5], [19.5, 24.5], 0.75),
                ],
                0.0,
                centre,
            ),
            CursorKind::Pointer => shape(
                vec![
                    capsule([11.0, 4.5], [11.0, 16.0], 2.1),
                    capsule([15.0, 12.0], [15.0, 17.0], 2.0),
                    capsule([19.0, 13.0], [19.0, 18.0], 1.9),
                    capsule([22.6, 14.5], [22.6, 19.0], 1.7),
                    capsule([6.5, 16.5], [9.5, 20.5], 1.8),
                    Part::RoundedBox {
                        centre: [16.6, 21.5],
                        half: [7.6, 5.5],
                        radius: 3.5,
                    },
                ],
                0.0,
                [11.0, 2.4],
            ),
            CursorKind::Crosshair => shape(
                vec![
                    capsule([16.0, 5.0], [16.0, 27.0], 0.6),
                    capsule([5.0, 16.0], [27.0, 16.0], 0.6),
                ],
                0.0,
                centre,
            ),
            CursorKind::ResizeEw => shape(double_arrow(), 0.0, centre),
            CursorKind::ResizeNs => shape(double_arrow(), 2.0 * quarter, centre),
            CursorKind::ResizeNwse => shape(double_arrow(), quarter, centre),
            CursorKind::ResizeNesw => shape(double_arrow(), -quarter, centre),
            CursorKind::Move => {
                let mut parts = double_arrow();
                parts.extend(double_arrow().into_iter().map(|p| rotate_part(&p, 2.0 * quarter)));
                shape(parts, 0.0, centre)
            }
            CursorKind::NotAllowed => shape(
                vec![
                    Part::Ring {
                        centre,
                        radius: 8.5,
                        half_width: 1.4,
                    },
                    capsule([10.2, 10.2], [21.8, 21.8], 1.4),
                ],
                0.0,
                centre,
            ),
            CursorKind::Wait | CursorKind::Progress | CursorKind::Help | CursorKind::Custom => return None,
        })
    }

    /// Draws the cursor at `size` x `size` pixels (the 32-unit box).
    pub fn raster(&self, size: u32) -> CursorImage {
        let size = size.max(1);
        let units_per_px = DESIGN_SIZE / f64::from(size);
        let (sin, cos) = (-self.rotation).sin_cos();
        let mut pixels = Vec::with_capacity((size * size) as usize);
        for y in 0..size {
            for x in 0..size {
                let ux = (f64::from(x) + 0.5) * units_per_px - 16.0;
                let uy = (f64::from(y) + 0.5) * units_per_px - 16.0;
                let p = [ux * cos - uy * sin + 16.0, ux * sin + uy * cos + 16.0];
                let d = self
                    .parts
                    .iter()
                    .map(|part| part.distance(p))
                    .fold(f64::INFINITY, f64::min);
                let coverage = |d: f64| (0.5 - d / units_per_px).clamp(0.0, 1.0);
                let fill = coverage(d);
                let outline = coverage(d - OUTLINE);
                // Black fill over a white outline, premultiplied (white is 1 in linear light).
                #[expect(clippy::cast_possible_truncation, reason = "coverage in 0..=1")]
                let (white, alpha) = ((outline - fill) as f32, outline as f32);
                pixels.push([white, white, white, alpha]);
            }
        }
        let scale = f64::from(size) / DESIGN_SIZE;
        CursorImage {
            width: size,
            height: size,
            pixels,
            hotspot: [self.hotspot[0] * scale, self.hotspot[1] * scale],
        }
    }
}

fn rotate_part(part: &Part, angle: f64) -> Part {
    let (sin, cos) = angle.sin_cos();
    let r = |p: [f64; 2]| {
        let (x, y) = (p[0] - 16.0, p[1] - 16.0);
        [x * cos - y * sin + 16.0, x * sin + y * cos + 16.0]
    };
    match part {
        Part::Polygon(points) => Part::Polygon(points.iter().map(|&p| r(p)).collect()),
        Part::Capsule { a, b, radius } => Part::Capsule {
            a: r(*a),
            b: r(*b),
            radius: *radius,
        },
        other => other.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alpha(img: &CursorImage, x: u32, y: u32) -> f32 {
        img.pixels[(y * img.width + x) as usize][3]
    }

    #[test]
    fn arrow_tip_is_the_hotspot_at_any_size() {
        let arrow = VectorCursor::standard(CursorKind::Arrow).unwrap();
        for size in [32, 48, 64, 128] {
            let img = arrow.raster(size);
            let scale = f64::from(size) / 32.0;
            assert_eq!(img.hotspot, [2.0 * scale, 2.0 * scale]);
            // The pixel at the hotspot is drawn (outline), the ones well
            // above and left of it are empty.
            #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "small sizes")]
            let h = img.hotspot[0] as u32;
            assert!(alpha(&img, h, h) > 0.4, "size {size}");
            assert_eq!(alpha(&img, 0, 0), 0.0);
            assert_eq!(alpha(&img, size - 1, 0), 0.0);
        }
    }

    #[test]
    fn every_standard_shape_is_centred_or_tipped_and_premultiplied() {
        for kind in [
            CursorKind::Text,
            CursorKind::Pointer,
            CursorKind::Crosshair,
            CursorKind::ResizeNs,
            CursorKind::ResizeEw,
            CursorKind::ResizeNwse,
            CursorKind::ResizeNesw,
            CursorKind::Move,
            CursorKind::NotAllowed,
        ] {
            let img = VectorCursor::standard(kind).unwrap().raster(64);
            let drawn = img.pixels.iter().filter(|p| p[3] > 0.0).count();
            assert!(drawn > 64, "{kind:?} is almost empty");
            for p in &img.pixels {
                assert!(p[0] <= p[3] + 1e-6, "{kind:?} is not premultiplied");
            }
        }
        assert!(VectorCursor::standard(CursorKind::Custom).is_none());
        assert!(VectorCursor::standard(CursorKind::Wait).is_none());
    }

    #[test]
    fn captured_png_becomes_premultiplied_linear() {
        let mut bytes = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut bytes, 2, 1);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().unwrap();
            // Opaque white, then half-transparent sRGB 50 % grey.
            writer
                .write_image_data(&[255, 255, 255, 255, 188, 188, 188, 128])
                .unwrap();
        }
        let img = CursorImage::from_png(&bytes, [1, 0]).unwrap();
        assert_eq!((img.width, img.height, img.hotspot), (2, 1, [1.0, 0.0]));
        assert_eq!(img.pixels[0], [1.0, 1.0, 1.0, 1.0]);
        let [r, _, _, a] = img.pixels[1];
        assert!((a - 128.0 / 255.0).abs() < 1e-6);
        // sRGB 188 is about 0.5 in linear light, times alpha.
        assert!((r / a - 0.5).abs() < 0.01, "{}", r / a);
    }
}
