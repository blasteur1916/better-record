//! NV12 helpers: encoded frame size and a reference BGRA → NV12 converter.
//!
//! Colour: the desktop is full-range sRGB (BT.709 primaries, sRGB transfer).
//! Video is BT.709 limited range ("studio swing": Y in 16..=235, Cb/Cr in
//! 16..=240), the format every player and platform expects. The conversion
//! works on gamma-encoded values, as broadcast practice and the GPU video
//! processor do.
//!
//! The CPU converter is the fallback when no video processor exists (basic
//! display adapters, CI) and the reference the GPU path is tested against.

use br_core::PhysicalSize;

/// Size of the encoded picture for a source of `size`: 4:2:0 chroma needs
/// even dimensions, so an odd width or height loses its last column or row.
/// The lost pixel is at the right or bottom edge, never scaled.
///
/// The muxer writes this size; the source geometry keeps the true size.
pub fn encoded_size(size: PhysicalSize) -> PhysicalSize {
    PhysicalSize::new(size.width & !1, size.height & !1)
}

/// Bytes of an NV12 picture without row padding.
pub fn nv12_len(size: PhysicalSize) -> usize {
    let luma = size.width as usize * size.height as usize;
    luma + luma / 2
}

const KR: f32 = 0.2126;
const KB: f32 = 0.0722;
const KG: f32 = 1.0 - KR - KB;

fn luma(r: f32, g: f32, b: f32) -> f32 {
    KR * r + KG * g + KB * b
}

fn to_y(l: f32) -> u8 {
    clamp_u8(16.0 + 219.0 * l / 255.0)
}

fn to_chroma(diff: f32, scale: f32) -> u8 {
    clamp_u8(128.0 + 224.0 * diff / (scale * 255.0))
}

fn clamp_u8(v: f32) -> u8 {
    // Rounded and clamped, so the cast cannot truncate or wrap.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "value clamped to 0..=255"
    )]
    let out = v.round().clamp(0.0, 255.0) as u8;
    out
}

/// Converts the top-left `size` pixels of a BGRA image to NV12, BT.709
/// limited range. `size` must be even (see [`encoded_size`]); `stride` is the
/// source row pitch in bytes. Chroma is the average of each 2x2 block.
///
/// Returns `None` if the source is too small for `size` and `stride`.
pub fn bgra_to_nv12(bgra: &[u8], stride: usize, size: PhysicalSize) -> Option<Vec<u8>> {
    let (w, h) = (size.width as usize, size.height as usize);
    if w % 2 != 0 || h % 2 != 0 || stride < w * 4 || bgra.len() < stride * h.saturating_sub(1) + w * 4 {
        return None;
    }
    let mut out = vec![0u8; nv12_len(size)];
    let (y_plane, uv_plane) = out.split_at_mut(w * h);

    let px = |x: usize, y: usize| {
        let i = y * stride + x * 4;
        (f32::from(bgra[i + 2]), f32::from(bgra[i + 1]), f32::from(bgra[i]))
    };

    for y in 0..h {
        for x in 0..w {
            let (r, g, b) = px(x, y);
            y_plane[y * w + x] = to_y(luma(r, g, b));
        }
    }
    for cy in 0..h / 2 {
        for cx in 0..w / 2 {
            let (mut r, mut g, mut b) = (0.0, 0.0, 0.0);
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let (pr, pg, pb) = px(cx * 2 + dx, cy * 2 + dy);
                r += pr / 4.0;
                g += pg / 4.0;
                b += pb / 4.0;
            }
            let l = luma(r, g, b);
            let i = cy * w + cx * 2;
            uv_plane[i] = to_chroma(b - l, 2.0 * (1.0 - KB));
            uv_plane[i + 1] = to_chroma(r - l, 2.0 * (1.0 - KR));
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(b: u8, g: u8, r: u8, size: PhysicalSize) -> Vec<u8> {
        [b, g, r, 255].repeat(size.width as usize * size.height as usize)
    }

    fn convert_solid(b: u8, g: u8, r: u8) -> (u8, u8, u8) {
        let size = PhysicalSize::new(4, 2);
        let nv12 = bgra_to_nv12(&solid(b, g, r, size), 16, size).unwrap();
        (nv12[0], nv12[8], nv12[9])
    }

    #[test]
    fn studio_swing_reference_values() {
        // ITU-R BT.709 limited range: black 16, white 235, neutral chroma 128.
        assert_eq!(convert_solid(0, 0, 0), (16, 128, 128));
        assert_eq!(convert_solid(255, 255, 255), (235, 128, 128));
        assert_eq!(convert_solid(128, 128, 128), (126, 128, 128));
        // Primaries: Y and the extreme chroma values of 100 % colour bars.
        assert_eq!(convert_solid(0, 0, 255), (63, 102, 240)); // red
        assert_eq!(convert_solid(0, 255, 0), (173, 42, 26)); // green
        assert_eq!(convert_solid(255, 0, 0), (32, 240, 118)); // blue
    }

    #[test]
    fn chroma_is_averaged_per_block() {
        let size = PhysicalSize::new(2, 2);
        // Left column red, right column blue.
        let mut img = Vec::new();
        for _ in 0..2 {
            img.extend_from_slice(&[0, 0, 255, 255, 255, 0, 0, 255]);
        }
        let nv12 = bgra_to_nv12(&img, 8, size).unwrap();
        assert_eq!(&nv12[..4], &[63, 32, 63, 32]);
        let purple = convert_solid(128, 0, 128);
        assert!(nv12[4].abs_diff(purple.1) <= 1 && nv12[5].abs_diff(purple.2) <= 1);
    }

    #[test]
    fn sizes_and_validation() {
        assert_eq!(encoded_size(PhysicalSize::new(641, 481)), PhysicalSize::new(640, 480));
        assert_eq!(
            encoded_size(PhysicalSize::new(1920, 1080)),
            PhysicalSize::new(1920, 1080)
        );
        assert_eq!(encoded_size(PhysicalSize::new(1, 1)), PhysicalSize::new(0, 0));
        assert_eq!(nv12_len(PhysicalSize::new(4, 2)), 12);
        let size = PhysicalSize::new(4, 2);
        let img = solid(0, 0, 0, size);
        assert!(bgra_to_nv12(&img, 16, PhysicalSize::new(3, 2)).is_none(), "odd width");
        assert!(bgra_to_nv12(&img, 8, size).is_none(), "stride shorter than a row");
        assert!(bgra_to_nv12(&img[..20], 16, size).is_none(), "buffer too short");
        // Padded rows (stride > width * 4) are accepted.
        let mut padded = Vec::new();
        for _ in 0..2 {
            padded.extend_from_slice(&solid(255, 255, 255, PhysicalSize::new(4, 1)));
            padded.extend_from_slice(&[0; 8]);
        }
        assert_eq!(bgra_to_nv12(&padded, 24, size).unwrap()[..8], [235; 8]);
    }
}
