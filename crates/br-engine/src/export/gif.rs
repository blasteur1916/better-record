//! An animated GIF: at most 256 colours per picture, and only what changes
//! from one to the next.

use std::borrow::Cow;
use std::io::Write;

use br_core::PhysicalSize;
use gif::{DisposalMethod, Encoder, EncodingError, Frame, Repeat};

/// A difference that nobody sees: the pixel stays as it is.
const TOLERANCE: u8 = 2;
/// Bits kept of each channel to count the colours.
const BITS: u32 = 6;
const BINS: usize = 1 << (3 * BITS);
/// One of the 256 is for "as before".
const COLORS: usize = 255;
/// How far a color is moved to mix two of the palette.
const SPREAD: i32 = 12;
const UNKNOWN: u8 = u8::MAX;

/// The order in which 64 neighbours change color, so that a mix of two shows
/// no pattern, and stays the same from picture to picture.
const BAYER: [[i32; 8]; 8] = [
    [0, 32, 8, 40, 2, 34, 10, 42],
    [48, 16, 56, 24, 50, 18, 58, 26],
    [12, 44, 4, 36, 14, 46, 6, 38],
    [60, 28, 52, 20, 62, 30, 54, 22],
    [3, 35, 11, 43, 1, 33, 9, 41],
    [51, 19, 59, 27, 49, 17, 57, 25],
    [15, 47, 7, 39, 13, 45, 5, 37],
    [63, 31, 55, 23, 61, 29, 53, 21],
];

type Rgb = [u8; 3];

fn bin(c: Rgb) -> usize {
    let part = |v: u8| usize::from(v >> (8 - BITS));
    part(c[0]) << (2 * BITS) | part(c[1]) << BITS | part(c[2])
}

fn differ(a: Rgb, b: Rgb, by: u8) -> bool {
    a.iter().zip(b).any(|(a, b)| a.abs_diff(b) > by)
}

/// A picture that waits to know how long it is shown.
struct Waiting {
    /// Number of the picture.
    since: u32,
    at: [u16; 4],
    palette: Vec<u8>,
    pixels: Vec<u8>,
}

pub(super) struct Animation<W: Write> {
    encoder: Encoder<W>,
    size: PhysicalSize,
    fps: u32,
    /// The colours on show, before the palette; empty at first.
    shown: Vec<Rgb>,
    now: Vec<Rgb>,
    waiting: Option<Waiting>,
    /// Pictures received.
    count: u32,
    colors: Colors,
}

impl<W: Write> Animation<W> {
    /// Each side of `size` is at most 65 535, and `fps` at most 50.
    pub(super) fn new(to: W, size: PhysicalSize, fps: u32) -> Result<Self, EncodingError> {
        let side = |v: u32| u16::try_from(v).unwrap_or(u16::MAX);
        let mut encoder = Encoder::new(to, side(size.width), side(size.height), &[])?;
        encoder.set_repeat(Repeat::Infinite)?;
        Ok(Self {
            encoder,
            size,
            fps,
            shown: Vec::new(),
            now: Vec::new(),
            waiting: None,
            count: 0,
            colors: Colors::new(),
        })
    }

    /// The next picture, as BGRA rows of `stride` bytes.
    pub(super) fn add(&mut self, bgra: &[u8], stride: usize) -> Result<(), EncodingError> {
        let width = self.size.width as usize;
        self.now.clear();
        for row in bgra.chunks(stride).take(self.size.height as usize) {
            self.now
                .extend(row[..width * 4].as_chunks::<4>().0.iter().map(|p| [p[2], p[1], p[0]]));
        }
        let number = self.count;
        self.count += 1;
        let first = self.shown.is_empty();
        if first {
            self.shown.clone_from(&self.now);
        }
        let changed = |i: usize| first || differ(self.now[i], self.shown[i], TOLERANCE);
        // The rectangle around what changed.
        let (mut left, mut right, mut top, mut bottom) = (width, 0, usize::MAX, 0);
        for i in (0..self.now.len()).filter(|i| changed(*i)) {
            let (x, y) = (i % width, i / width);
            (left, right) = (left.min(x), right.max(x + 1));
            (top, bottom) = (top.min(y), y + 1);
        }
        if top == usize::MAX {
            return Ok(());
        }
        let area = || (top..bottom).flat_map(move |y| (left..right).map(move |x| (x, y, y * width + x)));
        let palette = self
            .colors
            .palette(area().filter(|(.., i)| changed(*i)).map(|(.., i)| self.now[i]));
        let same = u8::try_from(palette.len()).unwrap_or(u8::MAX);
        let mut pixels = Vec::with_capacity((right - left) * (bottom - top));
        for (x, y, i) in area() {
            pixels.push(if changed(i) {
                self.colors.pick(&palette, self.now[i], x, y)
            } else {
                same
            });
        }
        for (.., i) in area() {
            if differ(self.now[i], self.shown[i], TOLERANCE) {
                self.shown[i] = self.now[i];
            }
        }
        self.show(number)?;
        let side = |v: usize| u16::try_from(v).unwrap_or(u16::MAX);
        let mut palette = palette.concat();
        palette.extend([0; 3]);
        self.waiting = Some(Waiting {
            since: number,
            at: [side(left), side(top), side(right - left), side(bottom - top)],
            palette,
            pixels,
        });
        Ok(())
    }

    /// Writes the picture that is shown until picture `end`.
    fn show(&mut self, end: u32) -> Result<(), EncodingError> {
        let Some(w) = self.waiting.take() else { return Ok(()) };
        // From the start each time: what is rounded does not add up.
        let hundredths = |n: u32| (u64::from(n) * 100 + u64::from(self.fps) / 2) / u64::from(self.fps);
        let mut left = hundredths(end) - hundredths(w.since);
        let same = u8::try_from(w.palette.len() / 3 - 1).unwrap_or(u8::MAX);
        let mut frame = Frame {
            delay: u16::try_from(left).unwrap_or(u16::MAX),
            dispose: DisposalMethod::Keep,
            transparent: Some(same),
            left: w.at[0],
            top: w.at[1],
            width: w.at[2],
            height: w.at[3],
            palette: Some(w.palette),
            buffer: Cow::Owned(w.pixels),
            ..Frame::default()
        };
        self.encoder.write_frame(&frame)?;
        // Longer than a picture can last (11 minutes): it is followed by
        // others that change nothing.
        left = left.saturating_sub(u64::from(u16::MAX));
        while left > 0 {
            frame.delay = u16::try_from(left).unwrap_or(u16::MAX);
            (frame.width, frame.height) = (1, 1);
            frame.buffer = Cow::Owned(vec![same]);
            self.encoder.write_frame(&frame)?;
            left = left.saturating_sub(u64::from(u16::MAX));
        }
        Ok(())
    }

    pub(super) fn finish(mut self) -> Result<W, EncodingError> {
        self.show(self.count)?;
        self.encoder.into_inner()
    }
}

/// Chooses the palette of a picture, and the color of its pixels.
struct Colors {
    /// Count and sum of the colors of each bin.
    bins: Vec<(u32, [u32; 3])>,
    used: Vec<usize>,
    /// The nearest color of the palette, by bin, once it was looked for.
    nearest: Vec<u8>,
    looked: Vec<usize>,
}

impl Colors {
    fn new() -> Self {
        Self {
            bins: vec![(0, [0; 3]); BINS],
            used: Vec::new(),
            nearest: vec![UNKNOWN; BINS],
            looked: Vec::new(),
        }
    }

    /// At most [`COLORS`] colors for `pixels`: the group of colors that is
    /// the most spread out is cut in two, until there are enough.
    fn palette(&mut self, pixels: impl Iterator<Item = Rgb>) -> Vec<Rgb> {
        for i in self.looked.drain(..) {
            self.nearest[i] = UNKNOWN;
        }
        for c in pixels {
            let i = bin(c);
            let (count, sum) = &mut self.bins[i];
            if *count == 0 {
                self.used.push(i);
            }
            *count += 1;
            for (s, v) in sum.iter_mut().zip(c) {
                *s += u32::from(v);
            }
        }
        let mean = |count: u32, sum: [u32; 3]| sum.map(|s| u8::try_from((s + count / 2) / count.max(1)).unwrap_or(255));
        let all: Vec<(Rgb, u32)> = self
            .used
            .drain(..)
            .map(|i| {
                let (count, sum) = std::mem::take(&mut self.bins[i]);
                (mean(count, sum), count)
            })
            .collect();
        let mut groups = vec![Group::new(all)];
        while groups.len() < COLORS {
            let widest = (0..groups.len())
                .filter(|i| groups[*i].range > 0)
                .max_by(|a, b| groups[*a].weight().total_cmp(&groups[*b].weight()));
            let Some(i) = widest else { break };
            let (a, b) = groups.swap_remove(i).split();
            groups.extend([a, b]);
        }
        groups.iter().map(Group::mean).collect()
    }

    fn nearest(&mut self, palette: &[Rgb], c: Rgb) -> u8 {
        let i = bin(c);
        if self.nearest[i] == UNKNOWN {
            // Green counts most for the eye, and blue least.
            let distance = |p: &Rgb| -> i32 {
                p.iter()
                    .zip(c)
                    .zip([3, 6, 2])
                    .map(|((a, b), w)| (i32::from(*a) - i32::from(b)).pow(2) * w)
                    .sum()
            };
            let best = (0..palette.len()).min_by_key(|i| distance(&palette[*i])).unwrap_or(0);
            self.nearest[i] = u8::try_from(best).unwrap_or(0);
            self.looked.push(i);
        }
        self.nearest[i]
    }

    /// The place in the palette for the color `c` at (`x`, `y`).
    fn pick(&mut self, palette: &[Rgb], c: Rgb, x: usize, y: usize) -> u8 {
        let best = self.nearest(palette, c);
        if !differ(palette[usize::from(best)], c, 1) {
            return best;
        }
        let shift = (BAYER[y % 8][x % 8] * 2 - 63) * SPREAD / 128;
        let moved = c.map(|v| u8::try_from((i32::from(v) + shift).clamp(0, 255)).unwrap_or(v));
        self.nearest(palette, moved)
    }
}

struct Group {
    colors: Vec<(Rgb, u32)>,
    pixels: u64,
    /// The channel that varies most, and by how much.
    channel: usize,
    range: u8,
}

impl Group {
    fn new(colors: Vec<(Rgb, u32)>) -> Self {
        let range = |channel: usize| {
            let values = colors.iter().map(|(c, _)| c[channel]);
            values.clone().max().unwrap_or(0) - values.min().unwrap_or(0)
        };
        let channel = (0..3).max_by_key(|c| range(*c)).unwrap_or(0);
        Self {
            channel,
            range: range(channel),
            pixels: colors.iter().map(|(_, n)| u64::from(*n)).sum(),
            colors,
        }
    }

    /// A small part of the picture with many colors counts too.
    fn weight(&self) -> f64 {
        f64::from(self.range) * (self.pixels as f64).sqrt()
    }

    /// Two groups with about as many pixels, none empty.
    fn split(mut self) -> (Self, Self) {
        self.colors.sort_unstable_by_key(|(c, _)| c[self.channel]);
        let mut seen = 0;
        let half = self
            .colors
            .iter()
            .position(|(_, n)| {
                seen += u64::from(*n);
                seen * 2 >= self.pixels
            })
            .unwrap_or(0);
        let at = (half + 1).min(self.colors.len() - 1).max(1);
        let rest = self.colors.split_off(at);
        (Self::new(self.colors), Self::new(rest))
    }

    fn mean(&self) -> Rgb {
        let sum = |channel: usize| -> u64 {
            self.colors
                .iter()
                .map(|(c, n)| u64::from(c[channel]) * u64::from(*n))
                .sum()
        };
        [0, 1, 2].map(|c| u8::try_from((sum(c) + self.pixels / 2) / self.pixels.max(1)).unwrap_or(255))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: PhysicalSize = PhysicalSize::new(64, 32);

    fn picture(color: impl Fn(usize, usize) -> Rgb) -> Vec<u8> {
        (0..32)
            .flat_map(|y| (0..64).map(move |x| (x, y)))
            .flat_map(|(x, y)| {
                let [r, g, b] = color(x, y);
                [b, g, r, 255]
            })
            .collect()
    }

    /// What a viewer shows: each picture, and its time in hundredths.
    fn play(file: &[u8]) -> Vec<(Vec<Rgb>, u16)> {
        let mut options = gif::DecodeOptions::new();
        options.set_color_output(gif::ColorOutput::RGBA);
        let mut decoder = options.read_info(file).unwrap();
        let mut canvas = vec![[0; 3]; 64 * 32];
        let mut out = Vec::new();
        while let Some(f) = decoder.read_next_frame().unwrap() {
            for (i, p) in f.buffer.as_chunks::<4>().0.iter().enumerate() {
                if p[3] > 0 {
                    let (x, y) = (i % usize::from(f.width), i / usize::from(f.width));
                    canvas[(y + usize::from(f.top)) * 64 + x + usize::from(f.left)] = [p[0], p[1], p[2]];
                }
            }
            out.push((canvas.clone(), f.delay));
        }
        out
    }

    fn animate(fps: u32, pictures: &[Vec<u8>]) -> Vec<u8> {
        let mut a = Animation::new(Vec::new(), SIZE, fps).unwrap();
        for p in pictures {
            a.add(p, 64 * 4).unwrap();
        }
        a.finish().unwrap()
    }

    #[test]
    fn plain_colors_are_exact_and_only_changes_are_written() {
        let white = picture(|_, _| [255, 255, 255]);
        let button = |x: usize, y: usize| (10..20).contains(&x) && (5..9).contains(&y);
        let pressed = picture(|x, y| if button(x, y) { [111, 78, 242] } else { [255, 255, 255] });
        let file = animate(20, &[white.clone(), white.clone(), pressed.clone(), pressed, white]);
        let shown = play(&file);
        assert_eq!(shown.iter().map(|s| s.1).collect::<Vec<_>>(), [10, 10, 5]);
        assert_eq!(shown[1].0[5 * 64 + 10], [111, 78, 242]);
        assert_eq!(shown[1].0[0], [255, 255, 255]);
        assert_eq!(shown[2].0, shown[0].0);
        // The button alone, not the picture again.
        let mut decoder = gif::DecodeOptions::new().read_info(&file[..]).unwrap();
        let _ = decoder.read_next_frame().unwrap();
        let f = decoder.read_next_frame().unwrap().unwrap();
        assert_eq!((f.left, f.top, f.width, f.height), (10, 5, 10, 4));
    }

    #[test]
    fn a_gradient_keeps_its_colors_on_average() {
        // 2048 colors, for 255 places.
        let color = |x: usize, y: usize| [(x * 4) as u8, (y * 8) as u8, 128];
        let shown = play(&animate(10, &[picture(color)]));
        for (bx, by) in (0..8).flat_map(|x| (0..4).map(move |y| (x * 8, y * 8))) {
            let mut off = [0i32; 3];
            for (x, y) in (bx..bx + 8).flat_map(|x| (by..by + 8).map(move |y| (x, y))) {
                let (is, was) = (shown[0].0[y * 64 + x], color(x, y));
                assert!(!differ(is, was, 24), "{x} {y}: {is:?} {was:?}");
                for c in 0..3 {
                    off[c] += i32::from(is[c]) - i32::from(was[c]);
                }
            }
            assert!(off.iter().all(|o| o.abs() < 64 * 6), "{bx} {by}: {off:?}");
        }
    }

    #[test]
    fn slow_changes_are_not_lost() {
        let steps: Vec<_> = (0..40u8).map(|n| picture(|_, _| [n, n, n])).collect();
        let shown = play(&animate(20, &steps));
        let last = shown.last().unwrap().0[0][0];
        assert!(last.abs_diff(39) <= TOLERANCE, "{last}");
        assert_eq!(shown.iter().map(|s| u32::from(s.1)).sum::<u32>(), 200);
    }

    #[test]
    fn a_very_long_still_lasts_as_long() {
        // 20 minutes at one picture per second.
        let mut a = Animation::new(Vec::new(), SIZE, 1).unwrap();
        let still = picture(|x, _| [x as u8; 3]);
        for _ in 0..1200 {
            a.add(&still, 64 * 4).unwrap();
        }
        let shown = play(&a.finish().unwrap());
        assert_eq!(shown.iter().map(|s| u32::from(s.1)).sum::<u32>(), 120_000);
    }
}
