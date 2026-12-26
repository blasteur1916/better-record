//! The shape of a recorded sound, to draw it.

use std::path::Path;

use crate::wav::WavReader;
use crate::{AudioError, SAMPLE_RATE};

/// More values than this would not be seen, even on a magnified timeline.
const MOST: u64 = 16_000;
/// Milliseconds a value covers at least.
const SHORTEST: u64 = 20;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wave {
    /// The loudest of each step, 0 to 255: the square root of the sample, so
    /// that a quiet voice is seen too.
    pub peaks: Vec<u8>,
    pub step_ms: u32,
}

/// Reads the whole file, a second at a time.
pub fn wave(path: &Path) -> Result<Wave, AudioError> {
    let mut wav = WavReader::open(path)?;
    let channels = usize::from(wav.channels());
    let per_ms = u64::from(SAMPLE_RATE / 1000);
    let step_ms = wav.frames().div_ceil(per_ms * MOST).max(SHORTEST);
    let step = usize::try_from(step_ms * per_ms).unwrap_or(usize::MAX);
    let count = usize::try_from(wav.frames().div_ceil(step_ms * per_ms)).unwrap_or(0);
    let steps = (SAMPLE_RATE as usize / step).max(1);
    let mut samples = vec![0.0; steps * step * channels];
    let mut peaks = Vec::with_capacity(count + steps);
    while peaks.len() < count {
        // Silence after the end.
        wav.read(i64::try_from(peaks.len() * step).unwrap_or(i64::MAX), &mut samples)?;
        peaks.extend(samples.chunks_exact(step * channels).map(|part| {
            let peak = part.iter().fold(0.0_f32, |m, s| m.max(s.abs()));
            #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "0 to 255")]
            let value = (peak.min(1.0).sqrt() * 255.0).round() as u8;
            value
        }));
    }
    peaks.truncate(count);
    Ok(Wave {
        peaks,
        step_ms: u32::try_from(step_ms).unwrap_or(u32::MAX),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wav::WavWriter;

    #[test]
    fn a_sound_is_drawn_where_it_is() {
        let dir = tempfile::tempdir().unwrap();
        for channels in [1, 2] {
            let path = dir.path().join(format!("{channels}.wav"));
            let mut w = WavWriter::create(&path, channels).unwrap();
            // 2.51 s, with a quarter of the full scale from 1 s to 1.5 s.
            let samples: Vec<f32> = (0..120_480)
                .map(|n| if (48_000..72_000).contains(&n) { -0.25 } else { 0.0 })
                .flat_map(|s| std::iter::repeat_n(s, usize::from(channels)))
                .collect();
            w.write(&samples).unwrap();
            let wave = wave(&path).unwrap();
            assert_eq!((wave.step_ms, wave.peaks.len()), (20, 126));
            for (i, p) in wave.peaks.iter().enumerate() {
                assert_eq!(*p, if (50..75).contains(&i) { 128 } else { 0 }, "{i}");
            }
        }
    }
}
