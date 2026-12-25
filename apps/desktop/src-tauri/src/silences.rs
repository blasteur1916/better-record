//! Clips without the silences of the recording.

use br_core::MediaTime;
use br_project::ItemId;
use br_project::input_log::{InputEvent, InputKind};

use crate::dto::{ClipBlock, ms};

/// Kept around something done on the screen: what leads to it, and what it
/// does.
const BEFORE: i64 = 500_000_000;
const AFTER: i64 = 1_000_000_000;
/// A clip shorter than this is not worth its two cuts (ms).
const SHORTEST_CLIP: u32 = 200;

/// `clips` without the parts of the recording in `gaps`, which are in order.
/// Pauses where something is done are kept around it when it is in `actions`.
pub(crate) fn remove(
    clips: &[ClipBlock],
    gaps: &[[MediaTime; 2]],
    actions: &[InputEvent],
    shortest: MediaTime,
) -> Vec<ClipBlock> {
    let gaps: Vec<[u32; 2]> = without_actions(gaps, actions, shortest.as_nanos())
        .into_iter()
        .map(|gap| gap.map(|t| ms(MediaTime::from_nanos(t))))
        .collect();
    let mut kept: Vec<ClipBlock> = Vec::new();
    for clip in clips {
        let mut from = clip.start_ms;
        let mut parts = Vec::new();
        for [start, end] in gaps
            .iter()
            .copied()
            .filter(|g| g[1] > clip.start_ms && g[0] < clip.end_ms)
        {
            parts.push([from, start.max(from)]);
            from = end.min(clip.end_ms);
        }
        parts.push([from, clip.end_ms]);
        let whole = parts.len() == 1;
        parts.retain(|[from, to]| whole || to - from >= SHORTEST_CLIP);
        kept.extend(parts.iter().enumerate().map(|(i, [start_ms, end_ms])| ClipBlock {
            id: if i == 0 {
                clip.id.clone()
            } else {
                ItemId::new().to_string()
            },
            start_ms: *start_ms,
            end_ms: *end_ms,
            speed: clip.speed,
        }));
    }
    // A video holds something.
    if kept.is_empty() { clips.to_vec() } else { kept }
}

fn without_actions(gaps: &[[MediaTime; 2]], actions: &[InputEvent], shortest: i64) -> Vec<[i64; 2]> {
    let done = |e: &&InputEvent| !matches!(e.kind, InputKind::Move | InputKind::CursorShape);
    let mut left = Vec::new();
    for gap in gaps {
        let [mut from, to] = gap.map(MediaTime::as_nanos);
        // In time order.
        for at in actions.iter().filter(done).map(|e| e.time.as_nanos()) {
            if at + AFTER <= from {
                continue;
            }
            if at - BEFORE >= to {
                break;
            }
            left.push([from, at - BEFORE]);
            from = at + AFTER;
        }
        left.push([from, to]);
    }
    left.retain(|[from, to]| to - from >= shortest);
    left
}

#[cfg(test)]
mod tests {
    use br_project::input_log::{Buttons, Modifiers};

    use super::*;

    fn clip(start_ms: u32, end_ms: u32, speed: u32) -> ClipBlock {
        ClipBlock {
            id: ItemId::new().to_string(),
            start_ms,
            end_ms,
            speed,
        }
    }

    fn gap(from: i64, to: i64) -> [MediaTime; 2] {
        [from, to].map(|t| MediaTime::from_nanos(t * 1_000_000))
    }

    fn event(at: i64, kind: InputKind) -> InputEvent {
        InputEvent {
            time: MediaTime::from_nanos(at * 1_000_000),
            kind,
            buttons: Buttons::default(),
            modifiers: Modifiers::default(),
            cursor_id: 0,
            x: 0.0,
            y: 0.0,
            data: 0,
        }
    }

    fn times(clips: &[ClipBlock]) -> Vec<(u32, u32, u32)> {
        clips.iter().map(|c| (c.start_ms, c.end_ms, c.speed)).collect()
    }

    const SECOND: MediaTime = MediaTime::from_nanos(1_000_000_000);

    #[test]
    fn silences_are_cut_out_of_each_clip() {
        let clips = [clip(1000, 10_000, 100), clip(12_000, 20_000, 200)];
        let gaps = [gap(0, 2000), gap(5000, 7000), gap(9900, 13_000), gap(18_000, 25_000)];
        let kept = remove(&clips, &gaps, &[], SECOND);
        assert_eq!(
            times(&kept),
            [(2000, 5000, 100), (7000, 9900, 100), (13_000, 18_000, 200)]
        );
        assert_eq!((&kept[0].id, &kept[2].id), (&clips[0].id, &clips[1].id));
        assert_ne!(kept[1].id, clips[0].id);
    }

    #[test]
    fn what_is_done_in_silence_stays() {
        let clips = [clip(0, 20_000, 100)];
        let gaps = [gap(5000, 15_000)];
        let events = [
            event(6000, InputKind::Move),
            event(9000, InputKind::Press),
            event(9100, InputKind::Release),
            event(14_500, InputKind::Press),
        ];
        let kept = remove(&clips, &gaps, &events, SECOND);
        assert_eq!(
            times(&kept),
            [(0, 5000, 100), (8500, 10_100, 100), (14_000, 20_000, 100)]
        );
    }

    #[test]
    fn nothing_to_remove_changes_nothing() {
        let clips = [clip(0, 100, 100), clip(150, 5000, 400)];
        assert_eq!(remove(&clips, &[], &[], SECOND), clips);
        // Nothing would be left.
        assert_eq!(remove(&clips, &[gap(0, 9000)], &[], SECOND), clips);
    }
}
