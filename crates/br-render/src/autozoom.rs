//! Where to zoom, from the clicks of a recording.

use br_core::MediaTime;

use crate::camera::ENTRY;

/// Clicks closer than this are one moment.
const JOIN: i64 = 2_500_000_000;
/// The zoom stays this long after the last click, to show what it did.
const HOLD: i64 = 1_600_000_000;
/// Between two zooms the whole picture is shown at least this long;
/// otherwise they are one.
const MIN_GAP: i64 = 1_200_000_000;
/// A click this close to the end is the one that stops the recording.
const STOP_CLICK: i64 = 1_000_000_000;

/// The enlargement of generated zooms.
pub const SCALE: f64 = 1.8;

/// Spans to zoom into, in order and apart, for `clicks` (in time order) of a
/// recording of length `duration`. The camera has arrived when the first
/// click of a span happens.
pub fn spans(clicks: &[MediaTime], duration: MediaTime) -> Vec<(MediaTime, MediaTime)> {
    let duration = duration.as_nanos();
    let mut spans: Vec<(i64, i64, i64)> = Vec::new();
    for click in clicks.iter().map(|c| c.as_nanos()) {
        if click < 0 || click >= duration - STOP_CLICK {
            continue;
        }
        let start = (click - ENTRY.as_nanos()).max(0);
        let end = (click + HOLD).min(duration);
        match spans.last_mut() {
            Some((_, last_end, last_click)) if click - *last_click <= JOIN || start - *last_end < MIN_GAP => {
                *last_end = end;
                *last_click = click;
            }
            _ => spans.push((start, end, click)),
        }
    }
    spans
        .into_iter()
        .map(|(start, end, _)| (MediaTime::from_nanos(start), MediaTime::from_nanos(end)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(clicks: &[i64], duration: i64) -> Vec<(i64, i64)> {
        let ms = |v: &i64| MediaTime::from_nanos(v * 1_000_000);
        let clicks: Vec<_> = clicks.iter().map(ms).collect();
        spans(&clicks, ms(&duration))
            .into_iter()
            .map(|(a, b)| (a.as_nanos() / 1_000_000, b.as_nanos() / 1_000_000))
            .collect()
    }

    #[test]
    fn clicks_close_together_share_a_zoom() {
        assert_eq!(found(&[3000, 4000, 6000], 20_000), [(2200, 7600)]);
        assert_eq!(found(&[3000, 9000], 20_000), [(2200, 4600), (8200, 10_600)]);
        // Zooming out for less than the minimum gap would only flicker.
        assert_eq!(found(&[3000, 6000], 20_000), [(2200, 7600)]);
    }

    #[test]
    fn spans_stay_inside_and_skip_the_stop_click() {
        assert_eq!(found(&[100, 9500], 10_000), [(0, 1700)]);
        assert_eq!(found(&[8900], 10_000), [(8100, 10_000)]);
        assert_eq!(found(&[], 10_000), []);
        assert_eq!(found(&[200], 900), []);
    }
}
