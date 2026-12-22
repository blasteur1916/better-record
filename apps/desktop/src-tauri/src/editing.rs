//! The clips and the sound of the open recording, as the editor changes them.

use br_core::{ErrorCode, MediaTime};
use br_project::schema::{AudioStyle, Clip, Edit};
use br_project::{ItemId, SegmentId, Timeline};

use crate::dto::{ClipBlock, SoundSettings, ms};
use crate::error::AppError;

/// Percent.
const SPEEDS: std::ops::RangeInclusive<u32> = 25..=1600;
const VOLUMES: std::ops::RangeInclusive<u32> = 0..=200;
const MAX_CLIPS: usize = 2000;

fn invalid(message: &str) -> AppError {
    AppError::new(ErrorCode::InvalidData, message)
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "clamped to a small positive range"
)]
fn percent(v: f64, range: &std::ops::RangeInclusive<u32>) -> u32 {
    (v * 100.0)
        .round()
        .clamp(f64::from(*range.start()), f64::from(*range.end())) as u32
}

/// The clips of `edit`; the whole recording as one when it has none.
pub fn clips(edit: &Edit, segment: SegmentId, duration: MediaTime) -> Vec<ClipBlock> {
    let blocks: Vec<ClipBlock> = edit
        .clips
        .iter()
        .filter(|c| c.segment == segment)
        .map(|c| ClipBlock {
            id: c.id.to_string(),
            start_ms: ms(c.src_in),
            end_ms: ms(c.src_out),
            speed: percent(c.speed, &SPEEDS),
        })
        .collect();
    if blocks.is_empty() {
        return vec![ClipBlock {
            id: ItemId::new().to_string(),
            start_ms: 0,
            end_ms: ms(duration),
            speed: 100,
        }];
    }
    blocks
}

/// Replaces the clips of `segment`: at least one, in the order of the
/// recording, without overlap. `edit` is unchanged on error. Times that did
/// not change to the millisecond keep their exact value.
pub fn set_clips(
    blocks: &[ClipBlock],
    edit: &mut Edit,
    segment: SegmentId,
    duration: MediaTime,
) -> Result<(), AppError> {
    if blocks.is_empty() {
        return Err(invalid("the video needs at least one clip"));
    }
    if blocks.len() > MAX_CLIPS {
        return Err(invalid("too many clips"));
    }
    // A split keeps an end in one clip and a start in another.
    let exact: Vec<MediaTime> = edit
        .clips
        .iter()
        .filter(|c| c.segment == segment)
        .flat_map(|c| [c.src_in, c.src_out])
        .chain([MediaTime::ZERO, duration])
        .collect();
    let time = |value: u32| {
        exact
            .iter()
            .copied()
            .find(|t| ms(*t) == value)
            .unwrap_or(MediaTime::from_nanos(i64::from(value) * 1_000_000))
            .min(duration)
    };
    let mut clips: Vec<Clip> = Vec::with_capacity(blocks.len());
    for b in blocks {
        let id: ItemId = b.id.parse().map_err(|_| invalid("a clip has an invalid id"))?;
        if clips.iter().any(|c| c.id == id) || edit.zooms.iter().any(|z| z.id == id) {
            return Err(invalid("a clip's id is already used"));
        }
        if !SPEEDS.contains(&b.speed) {
            return Err(invalid("a clip's speed is out of range"));
        }
        let (src_in, src_out) = (time(b.start_ms), time(b.end_ms));
        if src_in >= src_out {
            return Err(invalid("a clip must end after it starts"));
        }
        if clips.last().is_some_and(|c| src_in < c.src_out) {
            return Err(invalid("clips must follow each other"));
        }
        let old = edit.clips.iter().find(|c| c.id == id);
        clips.push(Clip {
            id,
            segment,
            src_in,
            src_out,
            speed: old
                .map(|c| c.speed)
                .filter(|s| percent(*s, &SPEEDS) == b.speed)
                .unwrap_or(f64::from(b.speed) / 100.0),
        });
    }
    edit.clips.retain(|c| c.segment != segment);
    edit.clips.append(&mut clips);
    Ok(())
}

pub fn timeline(edit: &Edit, segment: SegmentId, duration: MediaTime) -> Timeline {
    Timeline::new(&edit.clips, segment, duration)
}

impl SoundSettings {
    pub fn of(edit: &Edit) -> Self {
        let a = &edit.audio;
        Self {
            system_volume: percent(a.system_volume, &VOLUMES),
            microphone_volume: percent(a.microphone_volume, &VOLUMES),
            noise_reduction: a.noise_reduction,
            ducking: percent(a.ducking, &(0..=100)),
        }
    }

    /// `edit` is unchanged on error.
    pub fn apply(&self, edit: &mut Edit) -> Result<(), AppError> {
        if !VOLUMES.contains(&self.system_volume) || !VOLUMES.contains(&self.microphone_volume) || self.ducking > 100 {
            return Err(invalid("a sound setting is out of range"));
        }
        edit.audio = AudioStyle {
            system_volume: f64::from(self.system_volume) / 100.0,
            microphone_volume: f64::from(self.microphone_volume) / 100.0,
            noise_reduction: self.noise_reduction,
            ducking: f64::from(self.ducking) / 100.0,
        };
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SEGMENT: SegmentId = SegmentId::from_index(0);
    const DURATION: MediaTime = MediaTime::from_nanos(10_000_400_123);

    fn block(start_ms: u32, end_ms: u32, speed: u32) -> ClipBlock {
        ClipBlock {
            id: ItemId::new().to_string(),
            start_ms,
            end_ms,
            speed,
        }
    }

    #[test]
    fn splitting_and_cutting_keep_exact_times() {
        let mut edit = Edit::default();
        let whole = clips(&edit, SEGMENT, DURATION);
        set_clips(&whole, &mut edit, SEGMENT, DURATION).unwrap();
        assert_eq!(timeline(&edit, SEGMENT, DURATION).duration(), DURATION);
        let first = ClipBlock {
            end_ms: 4000,
            ..whole[0].clone()
        };
        let cut = [first, block(4000, 6000, 200), block(7000, 10_000, 100)];
        set_clips(&cut, &mut edit, SEGMENT, DURATION).unwrap();
        assert_eq!(edit.clips[2].src_out, DURATION);
        assert_eq!(clips(&edit, SEGMENT, DURATION), cut);
        assert_eq!(
            timeline(&edit, SEGMENT, DURATION).duration(),
            MediaTime::from_nanos(8_000_400_123)
        );
    }

    #[test]
    fn invalid_changes_do_nothing() {
        let mut edit = Edit::default();
        set_clips(&[block(0, 5000, 100)], &mut edit, SEGMENT, DURATION).unwrap();
        let before = edit.clone();
        let same = block(0, 1000, 100);
        for bad in [
            vec![],
            vec![block(3000, 3000, 100)],
            vec![block(0, 3000, 10)],
            vec![block(0, 3000, 100), block(2999, 5000, 100)],
            vec![block(20_000, 30_000, 100)],
            vec![
                same.clone(),
                ClipBlock {
                    start_ms: 1000,
                    end_ms: 2000,
                    ..same
                },
            ],
        ] {
            set_clips(&bad, &mut edit, SEGMENT, DURATION).unwrap_err();
            assert_eq!(edit, before);
        }
        let loud = SoundSettings {
            system_volume: 201,
            ..SoundSettings::of(&edit)
        };
        loud.apply(&mut edit).unwrap_err();
        assert_eq!(edit, before);
        let mut back = edit.clone();
        SoundSettings::of(&edit).apply(&mut back).unwrap();
        assert_eq!(back, edit);
    }
}
