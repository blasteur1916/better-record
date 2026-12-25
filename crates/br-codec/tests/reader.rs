//! Reading a video with a decoder that gives several frames at once.

// Test helpers outside `#[test]` functions are not covered by clippy.toml's test exemptions.
#![allow(clippy::unwrap_used)]

use std::collections::VecDeque;

use br_codec::CodecError;
use br_codec::reader::{Decoder, Mp4VideoReader, Sample};
use br_core::MediaTime;
use br_mux::{Mp4Writer, VideoSample, VideoTrackConfig};

/// The `avcC` box of a 1600x900 recording.
const AVCC: &[u8] = &[
    0x01, 0x64, 0x0c, 0x2a, 0xff, 0xe1, 0x00, 0x14, 0x67, 0x64, 0x0c, 0x2a, 0xac, 0x18, 0xd0, 0x0c, 0x80, 0xe7, 0xf3,
    0xcd, 0x40, 0x40, 0x40, 0x41, 0xe1, 0x10, 0x8d, 0x40, 0x01, 0x00, 0x04, 0x68, 0xce, 0x3c, 0x80, 0xfd, 0xf8, 0xf8,
    0x00,
];

/// Keeps its frames until it has some, then gives them all.
#[derive(Default)]
struct InBatches {
    inside: Vec<MediaTime>,
    ready: VecDeque<MediaTime>,
}

const BATCH: usize = 3;

impl Decoder for InBatches {
    type Frame = MediaTime;

    fn send(&mut self, sample: Sample<'_>) -> Result<(), CodecError> {
        self.inside.push(sample.time);
        if self.inside.len() == BATCH {
            self.ready.extend(self.inside.drain(..));
        }
        Ok(())
    }
    fn receive(&mut self) -> Option<MediaTime> {
        self.ready.pop_front()
    }
    fn pending(&self) -> usize {
        self.ready.len()
    }
    fn drain(&mut self) -> Result<(), CodecError> {
        self.ready.extend(self.inside.drain(..));
        Ok(())
    }
    fn flush(&mut self) -> Result<(), CodecError> {
        self.inside.clear();
        self.ready.clear();
        Ok(())
    }
    fn skip_until(&mut self, _: MediaTime) {}
    fn time(frame: &MediaTime) -> MediaTime {
        *frame
    }
}

#[test]
fn frames_given_together_are_all_shown() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("video.mp4");
    let mut writer = Mp4Writer::create(&path, &VideoTrackConfig::new(AVCC.to_vec(), 60)).unwrap();
    for n in 0..20_i64 {
        let time = MediaTime::from_nanos(n * 16_000_000);
        let keyframe = n % 8 == 0;
        let unit = [0, 0, 0, 1, if keyframe { 0x65 } else { 0x41 }, 0x88, 0x80];
        writer
            .write(&VideoSample {
                pts: time,
                dts: time,
                keyframe,
                annex_b: &unit,
            })
            .unwrap();
    }
    writer.finish().unwrap();

    let mut reader = Mp4VideoReader::open_with(&path, |_, _| Ok(InBatches::default())).unwrap();
    let times: Vec<_> = reader.frame_times().collect();
    // One after the other, then with jumps both ways.
    for i in (0..20).chain([4, 5, 7, 2, 19, 18, 0, 1]) {
        assert_eq!(*reader.frame_at(times[i]).unwrap(), times[i], "frame {i}");
        assert!(reader.frames_held() <= BATCH);
    }
}
