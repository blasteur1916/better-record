//! A picture read in four parts that overlap. Vision makes a large picture
//! smaller before it reads it, and then finds nothing in small letters.

use crate::{Area, Line};

/// The length of a part. Two of them share a fifth of the picture, in the
/// middle: a word there is whole in both.
const LENGTH: f64 = 0.6;
const MIDDLE: f64 = 0.5;
/// Smaller pictures are read at once.
const LARGE: (u32, u32) = (1000, 600);

/// Reads the picture with `read`, which is given a part (left, top, right,
/// bottom) and says where the words are in the whole.
pub(super) fn read<E>(
    width: u32,
    height: u32,
    mut read: impl FnMut(Area) -> Result<Vec<Line>, E>,
) -> Result<Vec<Line>, E> {
    if width < LARGE.0 && height < LARGE.1 {
        return read(Area([0.0, 0.0, 1.0, 1.0]));
    }
    let (near, far) = ((0.0, LENGTH), (1.0 - LENGTH, 1.0));
    let mut row = |(top, bottom): (f64, f64)| -> Result<Vec<Line>, E> {
        let left = read(Area([near.0, top, near.1, bottom]))?;
        let right = read(Area([far.0, top, far.1, bottom]))?;
        Ok(beside(left, right))
    };
    let above = row(near)?;
    let below = row(far)?;
    Ok(under(above, below))
}

fn place(line: &Line) -> Option<Area> {
    line.iter().map(|w| w.area).reduce(Area::with)
}

fn center(a: Area, side: usize) -> f64 {
    f64::midpoint(a.0[side], a.0[side + 2])
}

/// Whether both are at the same height: the middle of one is in the other.
fn level(a: Area, b: Area) -> bool {
    let within = |a: Area, b: Area| (b.0[1]..b.0[3]).contains(&center(a, 1));
    within(a, b) || within(b, a)
}

/// Each part gives the words of its half. A line across the middle is made
/// whole again.
fn beside(mut left: Vec<Line>, right: Vec<Line>) -> Vec<Line> {
    for line in &mut left {
        line.retain(|w| center(w.area, 0) < MIDDLE);
    }
    left.retain(|line| !line.is_empty());
    let mut alone = Vec::new();
    for mut line in right {
        // The same line in the other part ends in what they share.
        let start = line.first().map_or(1.0, |w| w.area.0[0]);
        let same = left.iter_mut().find(|l| {
            let (Some(a), Some(b)) = (place(l), place(&line)) else {
                return false;
            };
            // Two columns of a page are further apart than words.
            let space = 2.0 * (b.0[3] - b.0[1]);
            level(a, b) && a.0[2] + space > start.max(1.0 - LENGTH)
        });
        let end = same.as_ref().and_then(|l| l.last()).map_or(MIDDLE, |w| w.area.0[2]);
        line.retain(|w| center(w.area, 0) >= end);
        match same {
            Some(l)
                if line
                    .first()
                    .is_some_and(|w| w.area.0[0] - end < 2.0 * (w.area.0[3] - w.area.0[1])) =>
            {
                l.append(&mut line);
            }
            _ if line.is_empty() => {}
            _ => alone.push(line),
        }
    }
    left.append(&mut alone);
    left
}

/// The lines of the upper half, then those of the lower one.
fn under(mut above: Vec<Line>, below: Vec<Line>) -> Vec<Line> {
    let middle = |line: &Line| place(line).map(|a| center(a, 1));
    above.retain(|line| middle(line).is_some_and(|y| y < MIDDLE));
    let known: Vec<Area> = above.iter().filter_map(place).collect();
    let new = below.into_iter().filter(|line| {
        place(line).is_some_and(|a| {
            // Read twice, each time a little elsewhere.
            let twice = known.iter().any(|k| level(*k, a) && k.touches(a));
            // A line at the very middle can be left out above.
            !twice && center(a, 1) > MIDDLE - (a.0[3] - a.0[1]) / 2.0
        })
    });
    above.extend(new);
    above
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Word;

    /// A page of 100 letters by 50 lines, read like Vision does: what sticks
    /// out of a part is cut.
    fn page(lines: &[(usize, usize, &str)], jitter: f64) -> Vec<String> {
        let found = read::<()>(1920, 1080, |Area([l, t, r, b])| {
            let shift = if t > 0.0 { jitter } else { 0.0 };
            Ok(lines
                .iter()
                .filter_map(|&(x, y, text)| {
                    let (top, bottom) = (y as f64 / 50.0 + shift, (y + 1) as f64 / 50.0 + shift);
                    if top < t || bottom > b {
                        return None;
                    }
                    let mut line = Line::new();
                    let mut at = x;
                    for word in text.split(' ') {
                        let kept: Vec<(usize, char)> = word
                            .chars()
                            .enumerate()
                            .map(|(i, c)| (at + i, c))
                            .filter(|(i, _)| *i as f64 / 100.0 >= l && (*i + 1) as f64 / 100.0 <= r)
                            .collect();
                        if let (Some((from, _)), Some((to, _))) = (kept.first(), kept.last()) {
                            line.push(Word {
                                text: kept.iter().map(|(_, c)| c).collect(),
                                area: Area([*from as f64 / 100.0, top, (to + 1) as f64 / 100.0, bottom]),
                            });
                        }
                        at += word.len() + 1;
                    }
                    (!line.is_empty()).then_some(line)
                })
                .collect())
        })
        .unwrap_or_default();
        found
            .iter()
            .map(|l| l.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" "))
            .collect()
    }

    #[test]
    fn a_line_across_the_middle_is_whole_and_once() {
        for x in 20..58 {
            let text = "Card 4242 4242 4242 4242 jane.doe@mail.com";
            assert_eq!(page(&[(x, 10, text)], 0.0), [text], "{x}");
        }
    }

    #[test]
    fn a_line_is_read_once_at_any_height() {
        for y in 0..49 {
            for jitter in [-0.002, 0.0, 0.002] {
                assert_eq!(page(&[(5, y, "one two")], jitter), ["one two"], "{y} {jitter}");
            }
        }
    }

    #[test]
    fn columns_stay_apart() {
        let page = page(&[(5, 10, "left side"), (70, 10, "right side"), (5, 40, "below")], 0.0);
        assert_eq!(page, ["left side", "right side", "below"]);
    }

    #[test]
    fn a_small_picture_is_read_at_once() {
        let mut parts = Vec::new();
        let _ = read::<()>(640, 480, |part| {
            parts.push(part);
            Ok(Vec::new())
        });
        assert_eq!(parts, [Area([0.0, 0.0, 1.0, 1.0])]);
    }
}
