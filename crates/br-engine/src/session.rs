//! A recording on Windows: capture, encoding, muxing and input recording of
//! one segment into a `.brec` bundle.
//!
//! Start: the bundle is created and locked, then the capture session, the
//! encoder and the sound devices are prepared (slow, before any clock starts). Only then is the
//! origin (start gate) taken; input hooks and capture begin right after it,
//! so input and video share one timeline with nothing of the set-up in it.
//!
//! Stop, in this order, every step bounded:
//! 1. input hooks off, `input.bin` and its side files synced; sound files
//!    ended at that moment and synced;
//! 2. capture stopped (no new frames);
//! 3. encoder drained (bounded wait), remaining packets muxed;
//! 4. last fragment written and the MP4 synced;
//! 5. `project.json` rewritten as `complete`, lock released.

use std::fs::File;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};
use std::sync::mpsc::RecvTimeoutError;
use std::thread::JoinHandle;
use std::time::Duration;

use br_audio::SAMPLE_RATE;
use br_audio::win::capture::{Input, TrackRecorder};
use br_capture::wgc::{AdapterSelection, CaptureInfo, D3D11Device, WgcCapture};
use br_capture::{CaptureOptions, CaptureStats, CaptureTarget, EndReason, frame_interval};
use br_codec::mf::MfH264Encoder;
use br_codec::{EncodedPacket, EncoderConfig, EncoderInfo, EncoderPreference, EncoderStats};
use br_core::{MediaTime, MonoTime, MonotonicClock};
use br_input::win::InputRecorder;
use br_input::{GeometrySource, InputOptions, InputPaths, InputStats};
use br_mux::{Mp4Writer, MuxStats, VideoSample, VideoTrackConfig};
use br_platform::SystemClock;
use br_project::schema::{
    AudioTrack, AudioTracks, CaptureGeometry, CaptureSource, Clip, ColorInfo, InputTrack, RecordingStatus, Segment,
    VideoCodec, VideoTrack,
};
use br_project::{Bundle, BundlePath, ItemId, Project, SegmentId};
use serde::Serialize;

use crate::EngineError;
use crate::lock::BundleLock;

/// How often the frame loop checks for a stop request when no frame comes.
const POLL: Duration = Duration::from_millis(50);
/// Input events reach the disk at least this often.
const INPUT_FLUSH: Duration = Duration::from_millis(250);

#[derive(Debug, Clone)]
pub struct RecordingConfig {
    /// The `.brec` directory to create. It must not exist.
    pub bundle: PathBuf,
    pub target: CaptureTarget,
    /// Frame rate to guarantee while content moves (see `br_capture::frame_interval`).
    pub fps: u32,
    pub encoder: EncoderPreference,
    pub sound: SoundConfig,
    pub app_version: String,
}

/// Which sounds to record, each on its own track.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SoundConfig {
    /// What the computer plays. Skipped when it has no sound output.
    pub system: bool,
    pub microphone: Option<MicrophoneChoice>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MicrophoneChoice {
    Default,
    /// From `br_audio::win::microphones`.
    Id(String),
}

/// Live counters, readable while recording.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub frames: u64,
    pub packets: u64,
    pub bytes: u64,
    /// Time of the first video frame on the segment timeline, once known.
    pub first_frame: Option<MediaTime>,
    /// The capture source went away; the session should be stopped.
    pub source_lost: bool,
    /// The microphone is unplugged: silence is recorded until it is back.
    pub microphone_lost: bool,
    /// The pipeline stopped on an error (returned by `stop`); the session
    /// should be stopped.
    pub failed: bool,
}

#[derive(Default)]
struct SharedProgress {
    frames: AtomicU64,
    packets: AtomicU64,
    bytes: AtomicU64,
    first_frame_ns: AtomicI64,
    has_first_frame: AtomicBool,
    source_lost: AtomicBool,
    failed: AtomicBool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionInfo {
    pub bundle: PathBuf,
    pub segment: SegmentId,
    pub capture: CaptureInfo,
    pub encoder: EncoderInfo,
    pub frame_interval_ms: f64,
}

/// Everything that happened, for `br record` and for diagnostics.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionSummary {
    pub info: SessionInfo,
    pub duration: MediaTime,
    /// First video frame relative to the origin of `input.bin`. Video sample
    /// times are absolute on the same timeline, so nothing is ever shifted.
    pub video_start_offset: MediaTime,
    pub end_reason: Option<EndReason>,
    pub capture: CaptureStats,
    pub encoder: EncoderStats,
    pub mux: MuxStats,
    pub input: InputStats,
    /// Frames that reached the encoder before the MP4 could start (no
    /// keyframe yet). Expected zero.
    pub packets_before_keyframe: u64,
}

pub struct RecordingSession {
    bundle: Bundle,
    project: Project,
    lock: Option<BundleLock>,
    info: SessionInfo,
    origin: MonoTime,
    input: Option<InputRecorder>,
    sounds: Sounds,
    pump: Option<JoinHandle<Result<PumpOutcome, EngineError>>>,
    stop: Arc<AtomicBool>,
    progress: Arc<SharedProgress>,
}

impl std::fmt::Debug for RecordingSession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RecordingSession")
            .field("info", &self.info)
            .finish_non_exhaustive()
    }
}

struct PumpOutcome {
    capture: CaptureStats,
    encoder: EncoderStats,
    mux: Option<MuxStats>,
    end_reason: Option<EndReason>,
    packets_before_keyframe: u64,
}

#[derive(Default)]
struct Sounds {
    system: Option<TrackRecorder>,
    microphone: Option<TrackRecorder>,
}

impl Sounds {
    /// Opens the devices and creates the files.
    fn prepare(
        config: &SoundConfig,
        bundle: &Bundle,
        files: &SegmentFiles,
    ) -> Result<(Self, AudioTracks), EngineError> {
        let track = |input: Input, path: &BundlePath| {
            let track = AudioTrack {
                path: path.clone(),
                sample_rate: SAMPLE_RATE,
                channels: input.channels(),
            };
            TrackRecorder::prepare(input, &bundle.resolve(path)).map(|r| (r, track))
        };
        let system = config.system && {
            let output = br_audio::win::has_output();
            if !output {
                tracing::warn!("no sound output: the computer's sound is not recorded");
            }
            output
        };
        let system = system.then(|| track(Input::System, &files.system)).transpose()?;
        let microphone = config
            .microphone
            .as_ref()
            .map(|choice| {
                let id = match choice {
                    MicrophoneChoice::Default => None,
                    MicrophoneChoice::Id(id) => Some(id.clone()),
                };
                track(Input::Microphone(id), &files.microphone)
            })
            .transpose()?;
        let (system, system_track) = system.unzip();
        let (microphone, microphone_track) = microphone.unzip();
        Ok((
            Self { system, microphone },
            AudioTracks {
                system: system_track,
                microphone: microphone_track,
            },
        ))
    }

    fn begin(&self, origin: MonoTime) {
        for r in self.system.iter().chain(&self.microphone) {
            r.begin(origin);
        }
    }

    /// Ends both files, and gives the first error.
    fn stop(&mut self, end: MonoTime) -> Result<(), EngineError> {
        let mut outcome = Ok(());
        for r in self.system.take().into_iter().chain(self.microphone.take()) {
            outcome = outcome.and(r.stop(end).map_err(EngineError::from));
        }
        outcome
    }
}

impl RecordingSession {
    /// Creates the bundle and starts recording into it. If anything fails
    /// before the recording runs, the bundle (created by this call, so holding
    /// nothing else) is removed again.
    pub fn start(config: &RecordingConfig) -> Result<Self, EngineError> {
        let root = std::path::absolute(&config.bundle).map_err(|e| EngineError::io(&config.bundle, e))?;
        let bundle = Bundle::create(&root, &Project::new(&config.app_version))?;
        // Fails only if another process opened the new bundle in between: leave it to that process.
        let (lock, _) = BundleLock::acquire(bundle.root())?;
        // On failure, everything `begin` opened is closed before the removal.
        Self::begin(bundle, lock, config).inspect_err(|e| {
            tracing::warn!("recording did not start ({e}); removing {}", root.display());
            if let Err(e) = std::fs::remove_dir_all(&root) {
                tracing::warn!("could not remove {}: {e}", root.display());
            }
        })
    }

    fn begin(bundle: Bundle, lock: BundleLock, config: &RecordingConfig) -> Result<Self, EngineError> {
        let mut project = bundle.read_project()?;
        let segment_id = SegmentId::from_index(0);
        bundle.create_segment_dir(segment_id)?;

        let (source, display) = describe_target(&config.target)?;
        let selection = display.as_ref().map_or(AdapterSelection::Default, |d| {
            AdapterSelection::ForDisplay(d.id.clone())
        });
        let device = D3D11Device::create(&selection).or_else(|_| D3D11Device::create(&AdapterSelection::Default))?;
        let refresh = display.as_ref().and_then(|d| d.refresh_hz);
        let interval = frame_interval(refresh, Some(config.fps));
        let capture = WgcCapture::prepare(
            Arc::clone(&device),
            &CaptureOptions {
                target: config.target.clone(),
                frame_interval: interval,
            },
        )?;
        let capture_info = capture.info().clone();
        let encoder_config = EncoderConfig {
            preference: config.encoder,
            ..EncoderConfig::new(capture_info.initial_size, config.fps)
        };
        // Created before the origin: its start-up time is not part of the recording.
        let mut encoder = MfH264Encoder::new(Arc::clone(&device), &encoder_config, SystemClock.now())?;
        let encoder_info = encoder.info().clone();

        let seg = segment_paths(segment_id)?;
        let (sounds, audio) = Sounds::prepare(&config.sound, &bundle, &seg)?;
        let geometry_source = match &config.target {
            CaptureTarget::Display(id) => GeometrySource::Display(id.clone()),
            CaptureTarget::Window(id) => GeometrySource::Window(*id),
        };
        let (rect, scale) = match &config.target {
            CaptureTarget::Display(id) => br_platform::win32::display_geometry(id),
            CaptureTarget::Window(id) => br_platform::win32::window_geometry(*id),
        }
        .ok_or_else(|| EngineError::Internal("the capture target has no geometry".into()))?;
        project.segments.push(Segment {
            id: segment_id,
            duration: None,
            source,
            initial_geometry: CaptureGeometry { rect, scale },
            screen: VideoTrack {
                path: seg.video.clone(),
                codec: VideoCodec::H264,
                width: encoder_info.encoded_size.width,
                height: encoder_info.encoded_size.height,
                nominal_fps: config.fps,
                color: ColorInfo::BT709_LIMITED,
                // Provisional: set from the first frame (and by recovery from the MP4).
                start_offset: MediaTime::ZERO,
            },
            input: InputTrack {
                events: seg.events.clone(),
                cursors: seg.cursors.clone(),
                geometry: seg.geometry.clone(),
            },
            audio,
        });
        bundle.write_project(&project)?;

        // Start gate: one origin for input and video, taken when everything is ready.
        let origin = SystemClock.now();
        encoder.set_origin(origin)?;
        let input = InputRecorder::start(InputOptions {
            origin,
            paths: InputPaths::for_segment(bundle.root(), &segment_id.to_string()),
            geometry: Some(geometry_source),
            flush_interval: INPUT_FLUSH,
        })?;
        capture.begin()?;
        sounds.begin(origin);

        let stop = Arc::new(AtomicBool::new(false));
        let progress = Arc::new(SharedProgress::default());
        let pump = Pump {
            capture,
            encoder,
            mux: None,
            video_path: bundle.resolve(&seg.video),
            fps: config.fps,
            stop: Arc::clone(&stop),
            progress: Arc::clone(&progress),
            packets_before_keyframe: 0,
        };
        let pump = std::thread::Builder::new()
            .name("recording-pump".into())
            .spawn(move || {
                let progress = Arc::clone(&pump.progress);
                pump.run().inspect_err(|e| {
                    tracing::error!("recording pipeline failed: {e}");
                    progress.failed.store(true, Ordering::Relaxed);
                })
            })
            .map_err(|e| EngineError::Internal(e.to_string()))?;

        let info = SessionInfo {
            bundle: bundle.root().to_path_buf(),
            segment: segment_id,
            capture: capture_info,
            encoder: encoder_info,
            frame_interval_ms: interval.as_secs_f64() * 1e3,
        };
        Ok(Self {
            bundle,
            project,
            lock: Some(lock),
            info,
            origin,
            input: Some(input),
            sounds,
            pump: Some(pump),
            stop,
            progress,
        })
    }

    pub fn info(&self) -> &SessionInfo {
        &self.info
    }

    pub fn progress(&self) -> Progress {
        let p = &self.progress;
        Progress {
            frames: p.frames.load(Ordering::Relaxed),
            packets: p.packets.load(Ordering::Relaxed),
            bytes: p.bytes.load(Ordering::Relaxed),
            first_frame: p
                .has_first_frame
                .load(Ordering::Acquire)
                .then(|| MediaTime::from_nanos(p.first_frame_ns.load(Ordering::Relaxed))),
            source_lost: p.source_lost.load(Ordering::Relaxed),
            microphone_lost: self.sounds.microphone.as_ref().is_some_and(TrackRecorder::is_lost),
            failed: p.failed.load(Ordering::Relaxed),
        }
    }

    /// Time since the start gate.
    pub fn elapsed(&self) -> MediaTime {
        SystemClock.now().media_time_since(self.origin)
    }

    /// Stops in the documented order and finalizes the bundle. Every step
    /// runs even if an earlier one failed: on any error the bundle is still
    /// finalized (as `recovered`, from what reached the disk) and the first
    /// error is returned.
    pub fn stop(mut self) -> Result<SessionSummary, EngineError> {
        let end = SystemClock.now();
        let stop_time = end.media_time_since(self.origin);

        // 1. Input first: no more events, input.bin synced.
        let input = self
            .input
            .take()
            .map(InputRecorder::stop)
            .transpose()
            .map_err(EngineError::from);
        let sound = self.sounds.stop(end);
        // 2–4. Capture, encoder drain, MP4 sync, in the pump thread.
        self.stop.store(true, Ordering::Release);
        let outcome = self
            .pump
            .take()
            .ok_or_else(|| EngineError::Internal("already stopped".into()))
            .and_then(|pump| {
                pump.join()
                    .map_err(|_| EngineError::Internal("the recording thread panicked".into()))?
            });

        // 5. Finalize the project from what is on disk.
        let repaired = crate::recovery::repair_segments(&self.bundle, &mut self.project)?;
        let segment = repaired.first().cloned();
        let video_start_offset = segment.as_ref().map_or(MediaTime::ZERO, |s| s.start_offset);
        let duration = segment.as_ref().map_or(stop_time, |s| s.duration.max(stop_time));
        if let Some(s) = self.project.segments.first_mut() {
            s.duration = Some(duration);
        }
        if let Some(clip) = self.project.edit.clips.first_mut() {
            clip.src_out = duration;
        } else if let Some(s) = self.project.segments.first() {
            self.project.edit.clips.push(Clip {
                id: ItemId::new(),
                segment: s.id,
                src_in: MediaTime::ZERO,
                src_out: duration,
                speed: 1.0,
            });
        }
        self.project.status = if input.is_err() || sound.is_err() || outcome.is_err() {
            RecordingStatus::Recovered
        } else {
            RecordingStatus::Complete
        };
        self.bundle.write_project(&self.project)?;
        if let Some(lock) = self.lock.take() {
            lock.release();
        }

        let input = input?;
        sound?;
        let outcome = outcome?;
        Ok(SessionSummary {
            info: self.info.clone(),
            duration,
            video_start_offset,
            end_reason: outcome.end_reason,
            capture: outcome.capture,
            encoder: outcome.encoder,
            mux: outcome.mux.unwrap_or_default(),
            input: input.unwrap_or_default(),
            packets_before_keyframe: outcome.packets_before_keyframe,
        })
    }
}

impl Drop for RecordingSession {
    fn drop(&mut self) {
        // Not stopped explicitly: stop the threads; the bundle stays
        // `recording` and is repaired by the next recovery.
        self.stop.store(true, Ordering::Release);
        if let Some(input) = self.input.take() {
            let _ = input.stop();
        }
        if let Some(pump) = self.pump.take() {
            let _ = pump.join();
        }
    }
}

/// The frame loop: capture → encoder → muxer, on its own thread.
struct Pump {
    capture: WgcCapture,
    encoder: MfH264Encoder,
    mux: Option<Mp4Writer<File>>,
    video_path: PathBuf,
    fps: u32,
    stop: Arc<AtomicBool>,
    progress: Arc<SharedProgress>,
    packets_before_keyframe: u64,
}

impl Pump {
    fn run(mut self) -> Result<PumpOutcome, EngineError> {
        let mut end_reason = None;
        while !self.stop.load(Ordering::Acquire) {
            match self.capture.frames().recv_timeout(POLL) {
                Ok(frame) => {
                    let texture = frame.texture()?;
                    // Never waits: a busy encoder drops and counts.
                    self.encoder.encode(&texture, frame.valid_size(), frame.timing.pts)?;
                    self.progress.frames.fetch_add(1, Ordering::Relaxed);
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => {
                    end_reason = self.capture.end_reason();
                    self.progress.source_lost.store(true, Ordering::Relaxed);
                    break;
                }
            }
            let packets: Vec<EncodedPacket> = self.encoder.packets().collect();
            for p in &packets {
                self.write(p)?;
            }
        }

        // 2. Capture off: dropping the session returns every buffer.
        let capture = self.capture.stats();
        drop(self.capture);
        // 3. Drain: every queued frame is encoded (bounded by the encoder's drain timeout).
        let (rest, encoder) = self.encoder.finish()?;
        let mut mux = self.mux.take();
        for p in &rest {
            Self::write_into(
                &mut mux,
                &self.video_path,
                self.fps,
                None,
                p,
                &self.progress,
                &mut self.packets_before_keyframe,
            )?;
        }
        // 4. Last fragment written and synced.
        let mux = mux.map(Mp4Writer::finish).transpose()?;
        Ok(PumpOutcome {
            capture,
            encoder,
            mux,
            end_reason,
            packets_before_keyframe: self.packets_before_keyframe,
        })
    }

    fn write(&mut self, packet: &EncodedPacket) -> Result<(), EngineError> {
        let avcc = if self.mux.is_none() { self.encoder.avcc() } else { None };
        Self::write_into(
            &mut self.mux,
            &self.video_path,
            self.fps,
            avcc,
            packet,
            &self.progress,
            &mut self.packets_before_keyframe,
        )
    }

    /// Creates the MP4 at the first keyframe (its parameter sets give `avcC`),
    /// then appends.
    fn write_into(
        mux: &mut Option<Mp4Writer<File>>,
        path: &std::path::Path,
        fps: u32,
        avcc: Option<Vec<u8>>,
        packet: &EncodedPacket,
        progress: &SharedProgress,
        before_keyframe: &mut u64,
    ) -> Result<(), EngineError> {
        if mux.is_none() {
            let avcc = avcc.or_else(|| {
                let (sps, pps) = br_mux::h264::parameter_sets(&packet.data)?;
                br_mux::h264::avc_decoder_configuration_record(sps, pps).ok()
            });
            match (packet.keyframe, avcc) {
                (true, Some(avcc)) => {
                    *mux = Some(Mp4Writer::create(path, &VideoTrackConfig::new(avcc, fps))?);
                    progress.first_frame_ns.store(packet.pts.as_nanos(), Ordering::Relaxed);
                    progress.has_first_frame.store(true, Ordering::Release);
                }
                _ => {
                    *before_keyframe += 1;
                    return Ok(());
                }
            }
        }
        if let Some(m) = mux.as_mut() {
            m.write(&VideoSample {
                pts: packet.pts,
                dts: packet.dts,
                keyframe: packet.keyframe,
                annex_b: &packet.data,
            })?;
            progress.packets.fetch_add(1, Ordering::Relaxed);
            progress.bytes.store(m.stats().bytes, Ordering::Relaxed);
        }
        Ok(())
    }
}

struct SegmentFiles {
    video: BundlePath,
    system: BundlePath,
    microphone: BundlePath,
    events: BundlePath,
    cursors: BundlePath,
    geometry: BundlePath,
}

fn segment_paths(id: SegmentId) -> Result<SegmentFiles, EngineError> {
    let p = |name: &str| BundlePath::new(format!("{id}/{name}")).map_err(|e| EngineError::Internal(e.to_string()));
    Ok(SegmentFiles {
        video: p("screen.mp4")?,
        events: p("input.bin")?,
        cursors: p("cursors/index.json")?,
        geometry: p("geometry.json")?,
        system: p("system.wav")?,
        microphone: p("microphone.wav")?,
    })
}

/// How the project describes the target, and the display it is shown on.
fn describe_target(target: &CaptureTarget) -> Result<(CaptureSource, Option<br_platform::DisplayInfo>), EngineError> {
    let displays = br_platform::list_displays()?;
    match target {
        CaptureTarget::Display(id) => {
            let d = displays.into_iter().find(|d| &d.id == id).ok_or_else(|| {
                EngineError::Capture(br_capture::CaptureError::TargetNotFound(format!("display {id}")))
            })?;
            Ok((
                CaptureSource::Display {
                    display_id: d.id.clone(),
                    name: d.name.clone(),
                },
                Some(d),
            ))
        }
        CaptureTarget::Window(id) => {
            let w = br_platform::list_windows()?
                .into_iter()
                .find(|w| w.id == *id)
                .ok_or_else(|| {
                    EngineError::Capture(br_capture::CaptureError::TargetNotFound(format!("window {id}")))
                })?;
            let display = w
                .display
                .as_ref()
                .and_then(|d| displays.iter().find(|x| &x.id == d).cloned());
            Ok((
                CaptureSource::Window {
                    title: w.title,
                    executable: w.executable,
                },
                display,
            ))
        }
    }
}
