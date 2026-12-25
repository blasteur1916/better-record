//! The silences of a recorded voice.

use std::path::Path;

use br_core::MediaTime;

use crate::wav::WavReader;
use crate::{AudioError, SAMPLE_RATE};

/// Loudness is measured over 20 ms.
const WINDOW: usize = SAMPLE_RATE as usize / 50;
const WINDOW_NS: i64 = 20_000_000;
/// Left before and after what is said, in windows: the first and the last
/// sounds of a sentence are quiet.
const BEFORE: usize = 8;
const AFTER: usize = 12;
/// A shorter sound is a click or a key, not a voice.
const SHORTEST_VOICE: usize = 4;
/// Nothing below is heard (dB).
const NOTHING: f32 = -80.0;
/// Someone who speaks is louder than this, at times.
const VOICE: f32 = -50.0;
/// With less than this between the loudest and the quietest, nothing tells a
/// voice from what is around it.
const CONTRAST: f32 = 12.0;

/// Where nobody speaks for `shortest` or more: start and end of each, in
/// order. Empty when no voice can be told apart.
pub fn silences(path: &Path, shortest: MediaTime) -> Result<Vec<[MediaTime; 2]>, AudioError> {
    Ok(find(&loudness(path)?, shortest))
}

fn loudness(path: &Path) -> Result<Vec<f32>, AudioError> {
    let mut wav = WavReader::open(path)?;
    let channels = usize::from(wav.channels());
    // A second at a time.
    let mut samples = vec![0.0; SAMPLE_RATE as usize * channels];
    let frames = usize::try_from(wav.frames()).unwrap_or(usize::MAX);
    let mut levels = Vec::with_capacity(frames / WINDOW + 1);
    let mut at = 0;
    while at < frames {
        wav.read(i64::try_from(at).unwrap_or(i64::MAX), &mut samples)?;
        let here = (frames - at).min(SAMPLE_RATE as usize) * channels;
        for window in samples[..here].chunks(WINDOW * channels) {
            // Without what is constant: some microphones are off centre.
            let mean = window.iter().sum::<f32>() / window.len() as f32;
            let power = window.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / window.len() as f32;
            levels.push((10.0 * power.max(1e-12).log10()).max(NOTHING));
        }
        at += SAMPLE_RATE as usize;
    }
    Ok(levels)
}

fn find(levels: &[f32], shortest: MediaTime) -> Vec<[MediaTime; 2]> {
    let mut sorted = levels.to_vec();
    sorted.sort_unstable_by(f32::total_cmp);
    let at = |percent: usize| sorted.get(sorted.len() * percent / 100).copied().unwrap_or(NOTHING);
    let (around, voice) = (at(10), at(95));
    if voice < VOICE || voice - around < CONTRAST {
        return Vec::new();
    }
    let threshold = (around + (voice - around) * 0.35).max(voice - 35.0);

    // What is said, with its margins.
    let mut said: Vec<[usize; 2]> = Vec::new();
    let mut from = 0;
    for part in levels.chunk_by(|a, b| (*a > threshold) == (*b > threshold)) {
        let to = from + part.len();
        if part[0] > threshold && part.len() >= SHORTEST_VOICE {
            let margins = [from.saturating_sub(BEFORE), (to + AFTER).min(levels.len())];
            match said.last_mut() {
                Some(last) if margins[0] <= last[1] => last[1] = margins[1],
                _ => said.push(margins),
            }
        }
        from = to;
    }
    if said.is_empty() {
        return Vec::new();
    }
    let time =
        |window: usize| MediaTime::from_nanos(i64::try_from(window).unwrap_or(i64::MAX).saturating_mul(WINDOW_NS));
    let starts = std::iter::once(0).chain(said.iter().map(|s| s[1]));
    let ends = said.iter().map(|s| s[0]).chain([levels.len()]);
    starts
        .zip(ends)
        .filter(|(from, to)| to > from)
        .map(|(from, to)| [time(from), time(to)])
        .filter(|[from, to]| to.as_nanos() - from.as_nanos() >= shortest.as_nanos().max(1))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wav::WavWriter;

    const SECOND: i64 = 1_000_000_000;

    /// Seconds of (length, loudness): a voice goes up and down like syllables.
    fn record(parts: &[(f32, f32)], noise: f32) -> tempfile::NamedTempFile {
        let file = tempfile::NamedTempFile::new().unwrap();
        let mut seed = 1u32;
        let mut samples = Vec::new();
        for (length, loud) in parts {
            for i in (0..).take_while(|i| (*i as f32) < length * 48_000.0) {
                let t = i as f32 / 48_000.0;
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let hiss = (seed >> 16) as f32 / 32_768.0 - 1.0;
                let syllables = 0.6 + 0.4 * (t * 25.0).sin();
                samples.push((t * 1200.0).sin() * loud * syllables + hiss * noise);
            }
        }
        let mut wav = WavWriter::create(file.path(), 1).unwrap();
        wav.write(&samples).unwrap();
        wav.sync().unwrap();
        file
    }

    fn found(file: &tempfile::NamedTempFile, shortest: f64) -> Vec<[f64; 2]> {
        silences(file.path(), MediaTime::from_nanos((shortest * SECOND as f64) as i64))
            .unwrap()
            .into_iter()
            .map(|s| s.map(|t| t.as_nanos() as f64 / SECOND as f64))
            .collect()
    }

    fn near(found: &[[f64; 2]], expected: &[[f64; 2]]) -> bool {
        found.len() == expected.len()
            && found
                .iter()
                .flatten()
                .zip(expected.iter().flatten())
                .all(|(a, b)| (a - b).abs() < 0.06)
    }

    #[test]
    fn pauses_are_found_with_a_margin() {
        for noise in [0.0, 0.004] {
            let file = record(
                &[(2.0, 0.3), (3.0, 0.0), (2.0, 0.2), (0.5, 0.0), (1.0, 0.3), (2.0, 0.0)],
                noise,
            );
            let all = found(&file, 1.0);
            assert!(near(&all, &[[2.24, 4.84], [8.74, 10.5]]), "{noise}: {all:?}");
            let long = found(&file, 2.0);
            assert!(near(&long, &[[2.24, 4.84]]), "{noise}: {long:?}");
        }
    }

    #[test]
    fn a_click_does_not_end_a_silence() {
        let file = record(&[(2.0, 0.3), (1.5, 0.0), (0.03, 0.5), (1.5, 0.0), (2.0, 0.3)], 0.002);
        let all = found(&file, 1.0);
        assert!(near(&all, &[[2.24, 4.87]]), "{all:?}");
    }

    #[test]
    fn nothing_is_cut_without_a_voice() {
        for (parts, noise) in [
            (&[(5.0, 0.0)][..], 0.0),
            (&[(5.0, 0.0)], 0.01),
            // Someone who never stops.
            (&[(5.0, 0.3)], 0.002),
            (&[], 0.0),
        ] {
            assert_eq!(found(&record(parts, noise), 0.5), Vec::<[f64; 2]>::new());
        }
    }
}
