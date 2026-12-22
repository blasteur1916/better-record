//! What a recording looks like at one time: where the video is, how it and
//! the cursor move, and the clicks. The preview and the export both draw it.

use br_core::{MediaTime, PhysicalSize};
use br_project::ids::SegmentId;
use br_project::input_log::InputEvent;
use br_project::schema::{CameraStyle, ClickEffect, Edit, Zoom};

use crate::camera::Camera;
use crate::compositor::{ClickDraw, CursorDraw, MAX_CLICKS};
use crate::cursor::CursorTrack;
use crate::cursors::{CursorSet, cursor_at};
use crate::layout::Layout;
use crate::mapping::CaptureMapping;
use crate::typing::TypingTrack;

/// How long the shutter is open at full motion blur (ns).
const SHUTTER: f64 = 1e9 / 30.0;
/// How long a click's ring lives (ns).
const RING: i64 = 480_000_000;
/// The ring's final radius, in unscaled pixels for a cursor of size 1.
const RING_RADIUS: f64 = 24.0;
/// How much smaller the cursor gets while a button is pressed.
const PRESS_SHRINK: f64 = 0.18;
/// How far the cursor turns while pressed with [`ClickEffect::Tilt`], about
/// each axis (radians).
const PRESS_TILT: [f64; 2] = [0.32, 0.88];
/// The second ring of a ripple comes this much later (ns).
const RIPPLE_DELAY: i64 = 140_000_000;

/// One frame, but for the video itself and the background.
#[derive(Debug, Clone)]
pub struct Picture {
    pub layout: Layout,
    /// Where the video is when the shutter opens and closes.
    pub shutter: Option<[Layout; 2]>,
    pub cursor: Option<CursorDraw>,
    pub clicks: Vec<ClickDraw>,
}

/// A recorded segment's movements.
#[derive(Debug)]
pub struct Recording {
    segment: SegmentId,
    track: CursorTrack,
    typing: TypingTrack,
    mapping: CaptureMapping,
    cursors: CursorSet,
    /// What `camera` was made from.
    zooms: Vec<Zoom>,
    style: CameraStyle,
    camera: Camera,
}

impl Recording {
    pub fn new(segment: SegmentId, events: &[InputEvent], mapping: CaptureMapping, cursors: CursorSet) -> Self {
        Self {
            segment,
            track: CursorTrack::new(events),
            typing: TypingTrack::new(events),
            mapping,
            cursors,
            zooms: Vec::new(),
            style: CameraStyle::default(),
            camera: Camera::default(),
        }
    }

    pub fn picture(&mut self, time: MediaTime, canvas: PhysicalSize, edit: &Edit) -> Picture {
        if self.zooms != edit.zooms || self.style != edit.camera {
            self.camera = Camera::new(
                &edit.zooms,
                self.segment,
                &self.track,
                &self.typing,
                &self.mapping,
                edit.camera.follow,
            );
            self.style = edit.camera;
            self.zooms.clone_from(&edit.zooms);
        }
        let still = Layout::new(canvas, self.mapping.encoded_size(), &edit.canvas.frame);
        let layout_at = |t| still.with_view(&self.camera.view(t));
        let layout = layout_at(time);
        let around = |blur: f64| {
            #[expect(clippy::cast_possible_truncation, reason = "at most 17 ms")]
            let half = (blur.clamp(0.0, 1.0) * SHUTTER / 2.0) as i64;
            (half > 0).then(|| [-half, half].map(|d| MediaTime::from_nanos(time.as_nanos() + d)))
        };
        let shutter = around(edit.canvas.frame.motion_blur)
            .map(|times| times.map(layout_at))
            .filter(|[open, close]| open != close);

        let style = &edit.cursor;
        let mut cursor = cursor_at(time, &self.track, &self.mapping, &layout, &mut self.cursors, style);
        if let Some(cursor) = &mut cursor {
            let place = |t| {
                let p = self.track.smoothed(t, style.smoothing)?;
                let v = self.mapping.to_video(t, p.x, p.y);
                Some(layout_at(t).video_to_canvas(v.x, v.y))
            };
            if let Some([open, close]) = around(style.motion_blur)
                && let (Some(a), Some(b)) = (place(open), place(close))
            {
                cursor.motion = [b.0 - a.0, b.1 - a.1];
            }
            let pressed = self.track.pressed(time);
            match style.click_effect {
                ClickEffect::None => {}
                ClickEffect::Tilt => cursor.tilt = PRESS_TILT.map(|t| t * pressed),
                _ => cursor.scale *= 1.0 - PRESS_SHRINK * pressed,
            }
        }
        let clicks = self.clicks(time, &layout, style.click_effect, style.scale);
        Picture {
            layout,
            shutter,
            cursor,
            clicks,
        }
    }

    /// What is drawn for the clicks before `time`, for a cursor of `size`.
    fn clicks(&self, time: MediaTime, layout: &Layout, effect: ClickEffect, size: f64) -> Vec<ClickDraw> {
        let delays: &[i64] = match effect {
            ClickEffect::None | ClickEffect::Tilt => &[],
            ClickEffect::Ring | ClickEffect::Pulse => &[0],
            ClickEffect::Ripple => &[0, RIPPLE_DELAY],
        };
        let Some(longest) = delays.last() else {
            return Vec::new();
        };
        let since = MediaTime::from_nanos(time.as_nanos() - RING - longest);
        let mut draws: Vec<ClickDraw> = self
            .track
            .presses(since, time)
            .iter()
            .rev()
            .filter_map(|press| {
                let place = self.mapping.to_video(press.time, press.x, press.y);
                place.inside.then(|| {
                    let full = RING_RADIUS
                        * self.mapping.area_at(press.time).scale.get()
                        * size
                        * place.scale
                        * layout.scale();
                    (press.time, layout.video_to_canvas(place.x, place.y), full)
                })
            })
            .flat_map(|(pressed, at, full)| {
                delays.iter().filter_map(move |delay| {
                    let since = time.as_nanos() - pressed.as_nanos() - delay;
                    #[expect(clippy::cast_precision_loss, reason = "below a second")]
                    let age = since as f64 / RING as f64;
                    (0.0..1.0).contains(&age).then(|| click(effect, age, at, full))
                })
            })
            .take(MAX_CLICKS)
            .collect();
        draws.reverse();
        draws
    }
}

/// A click `age` (0 to 1) into its animation; `full` is the final radius.
fn click(effect: ClickEffect, age: f64, (x, y): (f64, f64), full: f64) -> ClickDraw {
    let left = 1.0 - age;
    // Fast at first, then slowing down.
    let grown = 1.0 - left * left * left;
    let (radius, width, opacity, fill) = if effect == ClickEffect::Pulse {
        (0.45 + 0.4 * grown, 0.0, 0.6 * left, 1.0)
    } else {
        (0.25 + 0.75 * grown, 0.05 + 0.13 * left, 0.9 * left.powf(1.4), 0.22)
    };
    ClickDraw {
        x,
        y,
        radius: full * radius,
        width: full * width,
        #[expect(clippy::cast_possible_truncation, reason = "0 to 1")]
        opacity: opacity as f32,
        fill,
    }
}

#[cfg(test)]
mod tests {
    use br_core::{PhysicalRect, ScaleFactor};
    use br_project::input_log::{Buttons, InputKind, Modifiers};
    use br_project::schema::CaptureGeometry;
    use br_project::tracks::{CursorIndex, CursorKind, CursorShape, GeometryTrack};

    use super::*;

    const VIDEO: PhysicalSize = PhysicalSize::new(1000, 500);

    fn ms(v: i64) -> MediaTime {
        MediaTime::from_nanos(v * 1_000_000)
    }

    fn event(t: i64, kind: InputKind, x: f32) -> InputEvent {
        InputEvent {
            time: ms(t),
            kind,
            buttons: Buttons::default(),
            modifiers: Modifiers::default(),
            cursor_id: 0,
            x,
            y: 250.0,
            data: 0,
        }
    }

    /// To the right at 1 px per ms until 500 ms, a click at 1000 ms.
    fn recording() -> Recording {
        let mut events = vec![event(0, InputKind::CursorShape, 0.0)];
        events.extend((0..63).map(|i| event(i * 8, InputKind::Move, i as f32 * 8.0)));
        events.push(event(1000, InputKind::Press, 496.0));
        events.push(event(1060, InputKind::Release, 496.0));
        let mapping = CaptureMapping::new(
            CaptureGeometry {
                rect: PhysicalRect::new(0, 0, VIDEO.width, VIDEO.height),
                scale: ScaleFactor::new(1.0).unwrap(),
            },
            &GeometryTrack::default(),
            VIDEO,
        );
        let index = CursorIndex {
            cursors: vec![CursorShape {
                id: 0,
                kind: CursorKind::Arrow,
                hotspot: [0, 0],
                image: None,
                scale: ScaleFactor::new(1.0).unwrap(),
            }],
        };
        let set = CursorSet::load(&index, std::path::Path::new("."));
        Recording::new(SegmentId::from_index(0), &events, mapping, set)
    }

    #[test]
    fn blur_follows_the_speed_and_the_setting() {
        let mut r = recording();
        let mut edit = Edit::default();
        edit.cursor.motion_blur = 1.0;
        let mut motion = |t, edit: &Edit| {
            let p = r.picture(ms(t), VIDEO, edit);
            (p.cursor.unwrap().motion, p.layout.scale())
        };
        let (moving, scale) = motion(250, &edit);
        // 1 px per ms for a thirtieth of a second.
        assert!((moving[0] / scale - 33.3).abs() < 1.0, "{moving:?}");
        assert!(moving[1].abs() < 1e-6);
        assert!(motion(1700, &edit).0[0].abs() < 1e-6);
        edit.cursor.motion_blur = 0.0;
        assert_eq!(motion(250, &edit).0, [0.0, 0.0]);
    }

    #[test]
    fn a_click_shows_a_ring_that_grows_and_fades() {
        let mut r = recording();
        let mut edit = Edit::default();
        let mut at = |t, edit: &Edit| r.picture(ms(t), VIDEO, edit);
        assert!(at(999, &edit).clicks.is_empty());
        let (early, late) = (at(1020, &edit), at(1300, &edit));
        assert_eq!((early.clicks.len(), late.clicks.len()), (1, 1));
        assert!(early.clicks[0].radius < late.clicks[0].radius);
        assert!(early.clicks[0].opacity > late.clicks[0].opacity);
        assert!(at(1481, &edit).clicks.is_empty());
        let (pressed, rested) = (at(1050, &edit).cursor.unwrap(), at(1600, &edit).cursor.unwrap());
        assert!(pressed.scale < rested.scale * 0.85);
        edit.cursor.click_effect = ClickEffect::Ripple;
        assert_eq!(at(1100, &edit).clicks.len(), 1);
        assert_eq!(at(1200, &edit).clicks.len(), 2);
        assert_eq!(at(1550, &edit).clicks.len(), 1);
        edit.cursor.click_effect = ClickEffect::Tilt;
        let tipped = at(1050, &edit);
        assert!(tipped.clicks.is_empty() && tipped.cursor.unwrap().tilt[1] > 0.5);
        assert_eq!(at(1600, &edit).cursor.unwrap().tilt, [0.0; 2]);
        edit.cursor.click_effect = ClickEffect::None;
        assert!(at(1020, &edit).clicks.is_empty());
        assert_eq!(at(1050, &edit).cursor.unwrap().scale, rested.scale);
    }
}
