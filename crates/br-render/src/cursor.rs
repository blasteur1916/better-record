//! The pointer over time, from a segment's input log: position (interpolated
//! between samples) and shape.

use br_core::MediaTime;
use br_project::input_log::{InputEvent, InputKind};
use br_project::tracks::HIDDEN_CURSOR;

/// Positions are written only when they change (hook events, or the 8 ms
/// poll). Two samples further apart than a few poll periods mean the
/// pointer stood still in between: it is held, not interpolated, or it
/// would drift towards where it goes next before it moved.
pub const MAX_INTERPOLATION_GAP: MediaTime = MediaTime::from_nanos(25_000_000);

#[derive(Debug, Clone, Copy, PartialEq)]
struct Position {
    time: MediaTime,
    x: f64,
    y: f64,
}

/// The pointer at one time.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PointerAt {
    /// Physical desktop pixels, continuous (the hotspot pixel's top-left).
    pub x: f64,
    pub y: f64,
    /// Index in the segment's cursor index; `None` while hidden or before
    /// any shape is known.
    pub shape: Option<u16>,
}

#[derive(Debug, Clone, Default)]
pub struct CursorTrack {
    positions: Vec<Position>,
    shapes: Vec<(MediaTime, u16)>,
}

impl CursorTrack {
    /// From the events of `input.bin`, in time order.
    pub fn new(events: &[InputEvent]) -> Self {
        let mut track = Self::default();
        for e in events {
            match e.kind {
                InputKind::Move | InputKind::Press | InputKind::Release => track.positions.push(Position {
                    time: e.time,
                    x: f64::from(e.x),
                    y: f64::from(e.y),
                }),
                InputKind::CursorShape => track.shapes.push((e.time, e.cursor_id)),
                InputKind::Wheel | InputKind::HorizontalWheel | InputKind::Shortcut => {}
            }
        }
        track.positions.sort_by_key(|p| p.time);
        track.shapes.sort_by_key(|s| s.0);
        track
    }

    pub fn is_empty(&self) -> bool {
        self.positions.is_empty()
    }

    /// Where the pointer is at `time`: linear between the samples around it,
    /// the first sample before them, the last one after them. `None` without
    /// any position.
    pub fn at(&self, time: MediaTime) -> Option<PointerAt> {
        let i = self.positions.partition_point(|p| p.time <= time);
        let (x, y) = match (
            i.checked_sub(1).and_then(|j| self.positions.get(j)),
            self.positions.get(i),
        ) {
            (Some(a), Some(b))
                if b.time > a.time && b.time.as_nanos() - a.time.as_nanos() <= MAX_INTERPOLATION_GAP.as_nanos() =>
            {
                #[expect(clippy::cast_precision_loss, reason = "interpolation weight")]
                let t = (time.as_nanos() - a.time.as_nanos()) as f64 / (b.time.as_nanos() - a.time.as_nanos()) as f64;
                (a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)
            }
            (Some(a), _) => (a.x, a.y),
            (None, Some(b)) => (b.x, b.y),
            (None, None) => return None,
        };
        let s = self.shapes.partition_point(|s| s.0 <= time);
        let shape = s
            .checked_sub(1)
            .map(|j| self.shapes[j].1)
            .or_else(|| self.shapes.first().map(|s| s.1))
            .filter(|&id| id != HIDDEN_CURSOR);
        Some(PointerAt { x, y, shape })
    }
}

#[cfg(test)]
mod tests {
    use br_project::input_log::{Buttons, Modifiers};

    use super::*;

    fn event(ms: i64, kind: InputKind, x: f32, y: f32, cursor_id: u16) -> InputEvent {
        InputEvent {
            time: MediaTime::from_nanos(ms * 1_000_000),
            kind,
            buttons: Buttons::default(),
            modifiers: Modifiers::default(),
            cursor_id,
            x,
            y,
            data: 0,
        }
    }

    fn at(track: &CursorTrack, ms: i64) -> PointerAt {
        track.at(MediaTime::from_nanos(ms * 1_000_000)).unwrap()
    }

    #[test]
    fn positions_are_interpolated_and_held_at_the_ends() {
        let track = CursorTrack::new(&[
            event(0, InputKind::CursorShape, 0.0, 0.0, 3),
            event(10, InputKind::Move, 100.0, 200.0, 3),
            event(20, InputKind::Move, 120.0, 180.0, 3),
            event(25, InputKind::Wheel, 999.0, 999.0, 3),
        ]);
        assert_eq!((at(&track, 0).x, at(&track, 0).y), (100.0, 200.0));
        assert_eq!((at(&track, 15).x, at(&track, 15).y), (110.0, 190.0));
        assert_eq!((at(&track, 99).x, at(&track, 99).y), (120.0, 180.0));
        assert_eq!(at(&track, 15).shape, Some(3));
    }

    #[test]
    fn a_still_pointer_is_held_until_it_moves() {
        // Still from 10 ms to 400 ms, then moving.
        let track = CursorTrack::new(&[
            event(10, InputKind::Move, 100.0, 100.0, 0),
            event(400, InputKind::Move, 104.0, 100.0, 0),
            event(408, InputKind::Move, 108.0, 100.0, 0),
        ]);
        assert_eq!(at(&track, 399).x, 100.0);
        assert_eq!(at(&track, 404).x, 106.0);
    }

    #[test]
    fn shapes_change_in_steps_and_hide() {
        let track = CursorTrack::new(&[
            event(0, InputKind::Move, 1.0, 1.0, 0),
            event(5, InputKind::CursorShape, 1.0, 1.0, 2),
            event(9, InputKind::CursorShape, 1.0, 1.0, HIDDEN_CURSOR),
        ]);
        // Before the first shape event, the first known shape.
        assert_eq!(at(&track, 1).shape, Some(2));
        assert_eq!(at(&track, 7).shape, Some(2));
        assert_eq!(at(&track, 9).shape, None);
        assert!(CursorTrack::new(&[]).at(MediaTime::ZERO).is_none());
    }
}
