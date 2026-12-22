//! The pictures that come with the app as backgrounds: original artwork made
//! by `tools/wallpapers/generate.py`, 2560 x 1440 JPEG, part of the binary so
//! that the preview, the export and the command line all have them.

use zune_jpeg::JpegDecoder;
use zune_jpeg::zune_core::bytestream::ZCursor;
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;

use crate::RenderError;

macro_rules! wallpapers {
    ($($name:literal),* $(,)?) => {
        /// Name (as in `project.json`) and JPEG file, in display order.
        const FILES: &[(&str, &[u8])] =
            &[$(($name, include_bytes!(concat!("../assets/wallpapers/", $name, ".jpg")))),*];
    };
}

wallpapers![
    "dusk", "iris", "summit", "orbit", "tide", "prism", "coast", "ember", "aurora", "fjord", "lagoon", "desert",
    "grove", "bloom", "eclipse", "pearl", "onyx", "smoke",
];

/// The names, in display order.
pub fn names() -> impl Iterator<Item = &'static str> {
    FILES.iter().map(|(name, _)| *name)
}

/// One size of a decoded picture: opaque sRGB RGBA, row-major.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Level {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// The picture `name` and its halved copies down to a few pixels (a mip
/// chain); `None` if there is no such wallpaper.
pub(crate) fn decode(name: &str) -> Option<Result<Vec<Level>, RenderError>> {
    let (_, file) = FILES.iter().find(|(n, _)| *n == name)?;
    Some(decode_jpeg(file).map(|full| {
        let mut levels = vec![full];
        while let Some(last) = levels.last()
            && last.width.min(last.height) >= 16
        {
            levels.push(halve(last));
        }
        levels
    }))
}

fn decode_jpeg(file: &[u8]) -> Result<Level, RenderError> {
    let options = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGBA);
    let mut decoder = JpegDecoder::new_with_options(ZCursor::new(file), options);
    let rgba = decoder.decode().map_err(|e| RenderError::Image(e.to_string()))?;
    let (width, height) = decoder
        .dimensions()
        .and_then(|(w, h)| Some((u32::try_from(w).ok()?, u32::try_from(h).ok()?)))
        .ok_or_else(|| RenderError::Image("a JPEG without a size".into()))?;
    Ok(Level { width, height, rgba })
}

/// Half the size, as wgpu sizes the next mip level (rounded down).
fn halve(level: &Level) -> Level {
    let (width, height) = (level.width / 2, level.height / 2);
    let stride = level.width as usize * 4;
    let mut rgba = Vec::with_capacity(width as usize * height as usize * 4);
    for y in 0..height as usize {
        let top = &level.rgba[2 * y * stride..][..stride];
        let bottom = &level.rgba[(2 * y + 1) * stride..][..stride];
        for (a, b) in top.chunks_exact(8).zip(bottom.chunks_exact(8)) {
            for c in 0..4 {
                let sum = u16::from(a[c]) + u16::from(a[c + 4]) + u16::from(b[c]) + u16::from(b[c + 4]);
                rgba.push(u8::try_from((sum + 2) / 4).unwrap_or(u8::MAX));
            }
        }
    }
    Level { width, height, rgba }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_wallpaper_decodes_with_its_smaller_copies() {
        for name in names() {
            let levels = decode(name).unwrap().unwrap();
            assert_eq!((levels[0].width, levels[0].height), (2560, 1440), "{name}");
            for (i, l) in levels.iter().enumerate() {
                assert_eq!((l.width, l.height), (2560 >> i, 1440 >> i), "{name}");
                assert_eq!(l.rgba.len(), l.width as usize * l.height as usize * 4, "{name}");
                assert!(l.rgba.iter().skip(3).step_by(4).all(|&a| a == 255), "{name}");
            }
        }
        assert!(decode("no-such-picture").is_none());
    }
}
