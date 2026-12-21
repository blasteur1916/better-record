//! Frame-accurate random access into a recorded fMP4 (`br-mux`), decoded by
//! [`MfH264Decoder`].
//!
//! The sample index comes from the file (`br_mux::read`), not from a Media
//! Foundation source: times are the exact 10 MHz ticks that were written
//! (variable frame rate), and the keyframe before any time is known without
//! decoding anything.
//!
//! [`frame_at`](Mp4VideoReader::frame_at) returns the frame shown at a time:
//! the last sample starting at or before it.
//! - Moving forward within reach, it keeps decoding from where it is.
//! - Otherwise (backwards, or past a later keyframe) it flushes the decoder
//!   and starts again from the keyframe at or before the target, discarding
//!   the frames before the target as they come out.
//!
//! Only the returned frame is kept: every other decoded surface goes back to
//! the decoder's pool at once, so scrubbing cannot exhaust it.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use br_capture::wgc::D3D11Device;
use br_core::{MediaTime, PhysicalSize};
use br_mux::h264::{AvcConfig, length_prefixed_to_annex_b};
use br_mux::{Mp4Info, Nclx};
use serde::Serialize;

use super::decoder::{DecodedFrame, DecoderInfo, DecoderStats, MfH264Decoder};
use crate::CodecError;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReaderStats {
    /// Requests that restarted decoding at a keyframe.
    pub seeks: u64,
    /// Requests served by decoding forward from the current position.
    pub sequential: u64,
    /// Requests served by the frame already held.
    pub cached: u64,
    /// Frames decoded only to reach a target, then dropped.
    pub discarded: u64,
    pub samples_read: u64,
    pub bytes_read: u64,
}

#[derive(Debug, Clone)]
struct Entry {
    time: MediaTime,
    duration: MediaTime,
    keyframe: bool,
    range: std::ops::Range<u64>,
}

pub struct Mp4VideoReader {
    path: PathBuf,
    file: File,
    info: Mp4Info,
    config: AvcConfig,
    entries: Vec<Entry>,
    decoder: MfH264Decoder,
    /// Index of the next sample to send to the decoder.
    next_input: usize,
    /// The decoder has the reference chain to decode `next_input` onwards.
    positioned: bool,
    /// The frame returned last, and its sample index.
    held: Option<(usize, DecodedFrame)>,
    scratch: Vec<u8>,
    stats: ReaderStats,
}

impl std::fmt::Debug for Mp4VideoReader {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Mp4VideoReader")
            .field("path", &self.path)
            .field("samples", &self.entries.len())
            .field("stats", &self.stats)
            .finish_non_exhaustive()
    }
}

impl Mp4VideoReader {
    pub fn open(path: &Path, device: Arc<D3D11Device>) -> Result<Self, CodecError> {
        let info = br_mux::read(path).map_err(|e| CodecError::Container(e.to_string()))?;
        let config = AvcConfig::parse(&info.avcc)?;
        let entries: Vec<Entry> = info
            .samples()
            .map(|s| Entry {
                time: info.time_of(s),
                duration: br_mux::timing::ticks_to_time(u64::from(s.duration), info.timescale),
                keyframe: s.keyframe,
                range: s.range.clone(),
            })
            .collect();
        if entries.is_empty() {
            return Err(CodecError::Container("the video has no complete fragment".into()));
        }
        if !entries[0].keyframe {
            return Err(CodecError::Container("the video does not start with a keyframe".into()));
        }
        let file = File::open(path).map_err(|e| CodecError::Container(format!("{}: {e}", path.display())))?;
        let decoder = MfH264Decoder::new(device, info.size)?;
        Ok(Self {
            path: path.to_path_buf(),
            file,
            info,
            config,
            entries,
            decoder,
            next_input: 0,
            positioned: false,
            held: None,
            scratch: Vec::new(),
            stats: ReaderStats::default(),
        })
    }

    pub fn size(&self) -> PhysicalSize {
        self.info.size
    }

    /// The `colr` box: the colour the frames must be converted with.
    pub fn colour(&self) -> Option<Nclx> {
        self.info.colour
    }

    /// Time of the first frame (the segment's video start offset).
    pub fn start(&self) -> MediaTime {
        self.entries[0].time
    }

    /// End of the last frame.
    pub fn end(&self) -> MediaTime {
        self.entries.last().map_or(MediaTime::ZERO, |e| {
            MediaTime::from_nanos(e.time.as_nanos() + e.duration.as_nanos())
        })
    }

    pub fn frame_count(&self) -> usize {
        self.entries.len()
    }

    /// Presentation times of every frame.
    pub fn frame_times(&self) -> impl Iterator<Item = MediaTime> + '_ {
        self.entries.iter().map(|e| e.time)
    }

    pub fn decoder_info(&self) -> &DecoderInfo {
        self.decoder.info()
    }

    pub fn decoder_stats(&self) -> DecoderStats {
        self.decoder.stats()
    }

    pub fn stats(&self) -> ReaderStats {
        self.stats
    }

    /// Decoder surfaces held by the reader: the returned frame, and frames
    /// decoded but not yet consumed (0 between calls).
    pub fn frames_held(&self) -> usize {
        usize::from(self.held.is_some()) + self.decoder.pending()
    }

    /// The sample shown at `time`: the last one starting at or before it
    /// (the first one before the video starts).
    pub fn index_at(&self, time: MediaTime) -> usize {
        self.entries.partition_point(|e| e.time <= time).saturating_sub(1)
    }

    /// The frame shown at `time`, decoded. It stays valid until the next call.
    pub fn frame_at(&mut self, time: MediaTime) -> Result<&DecodedFrame, CodecError> {
        let target = self.index_at(time);
        if self.held.as_ref().is_some_and(|(i, _)| *i == target) {
            self.stats.cached += 1;
            return self.held_frame();
        }
        let key = (0..=target).rev().find(|&i| self.entries[i].keyframe).unwrap_or(0);
        let current = self.held.as_ref().map(|(i, _)| *i);
        // Forward within reach: the decoder holds the reference chain, and no
        // keyframe lies between what it was given and the target.
        let forward = self.positioned && current.is_some_and(|c| c < target) && key < self.next_input;
        self.held = None;
        if forward {
            self.stats.sequential += 1;
        } else {
            self.decoder.flush()?;
            self.next_input = key;
            self.positioned = true;
            self.stats.seeks += 1;
        }

        loop {
            while let Some(frame) = self.decoder.receive() {
                match self.index_of(frame.pts) {
                    Some(i) if i == target => {
                        self.held = Some((i, frame));
                        // Whatever else the decoder already gave back is not needed.
                        while self.decoder.receive().is_some() {
                            self.stats.discarded += 1;
                        }
                        return self.held_frame();
                    }
                    Some(i) if i < target => self.stats.discarded += 1,
                    _ => {
                        return Err(CodecError::Container(format!(
                            "the decoder returned a frame at {:?}, not a sample time of the file",
                            frame.pts
                        )));
                    }
                }
            }
            if self.next_input < self.entries.len() {
                self.send(self.next_input)?;
                self.next_input += 1;
            } else {
                // End of the file: the last frames are still in the decoder.
                self.decoder.drain()?;
                // After a drain the decoder restarts at a keyframe.
                self.positioned = false;
                if self.decoder.pending() == 0 {
                    return Err(CodecError::Container(format!(
                        "frame {target} could not be decoded from {}",
                        self.path.display()
                    )));
                }
            }
        }
    }

    fn held_frame(&self) -> Result<&DecodedFrame, CodecError> {
        self.held
            .as_ref()
            .map(|(_, f)| f)
            .ok_or(CodecError::Unsupported("no frame held"))
    }

    fn index_of(&self, pts: MediaTime) -> Option<usize> {
        self.entries.binary_search_by(|e| e.time.cmp(&pts)).ok()
    }

    fn send(&mut self, index: usize) -> Result<(), CodecError> {
        let entry = self.entries[index].clone();
        let len = usize::try_from(entry.range.end - entry.range.start)
            .map_err(|_| CodecError::Container("sample too large".into()))?;
        let mut sample = vec![0u8; len];
        self.file
            .seek(SeekFrom::Start(entry.range.start))
            .and_then(|_| self.file.read_exact(&mut sample))
            .map_err(|e| CodecError::Container(format!("{}: {e}", self.path.display())))?;
        self.stats.samples_read += 1;
        self.stats.bytes_read += len as u64;

        self.scratch.clear();
        if entry.keyframe {
            // The muxer keeps parameter sets in `avcC` only.
            self.scratch.extend(self.config.annex_b_parameter_sets());
        }
        length_prefixed_to_annex_b(&sample, self.config.length_size, &mut self.scratch)?;
        let data = std::mem::take(&mut self.scratch);
        let result = self.decoder.send(&data, entry.time, entry.duration, entry.keyframe);
        self.scratch = data;
        result
    }
}
