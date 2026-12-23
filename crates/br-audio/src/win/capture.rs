//! Records one sound source into a WAV file aligned with the recording.
//!
//! Its thread polls the device every 10 ms, which has a second of room, puts
//! the packets on the timeline ([`Aligner`]) and writes them. A device that
//! is unplugged, or replaced as the default, is opened again when possible;
//! meanwhile the file holds silence.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel, sync_channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use br_core::{MediaTime, MonoTime, MonotonicClock};
use br_platform::SystemClock;
use windows::Win32::Media::Audio::{
    AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_BUFFERFLAGS_TIMESTAMP_ERROR, AUDCLNT_STREAMFLAGS_LOOPBACK, IAudioCaptureClient,
    IAudioClient, IMMDeviceEnumerator, eCapture, eRender,
};

use super::{Com, default_device, device_by_id, device_id, enumerator, open_client, win32};
use crate::align::Aligner;
use crate::wav::WavWriter;
use crate::{AudioError, SAMPLE_RATE, frame_of};

const POLL: Duration = Duration::from_millis(10);
const BUFFER_MS: i64 = 1000;
/// What a crash can lose.
const SYNC_PERIOD: Duration = Duration::from_secs(1);
/// How often the default device is checked, and a lost one tried again.
const CHECK_PERIOD: Duration = Duration::from_secs(1);
/// A packet may arrive this long after its sound. Nothing by then: silence.
const LATENESS: MediaTime = MediaTime::from_nanos(400_000_000);
/// Opening a device may be slow (Bluetooth).
const OPEN_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Input {
    /// What the computer plays, on the default output.
    System,
    /// A microphone by its id, or the default one.
    Microphone(Option<String>),
}

impl Input {
    pub fn channels(&self) -> u16 {
        match self {
            Self::System => 2,
            Self::Microphone(_) => 1,
        }
    }
}

struct Device {
    client: IAudioClient,
    capture: IAudioCaptureClient,
    id: String,
}

impl Device {
    fn open(enumerator: &IMMDeviceEnumerator, input: &Input) -> Result<Self, AudioError> {
        let (device, flags) = match input {
            Input::System => (
                default_device(enumerator, eRender)?.ok_or(AudioError::NoDevice("sound output"))?,
                AUDCLNT_STREAMFLAGS_LOOPBACK,
            ),
            Input::Microphone(None) => (
                default_device(enumerator, eCapture)?.ok_or(AudioError::NoDevice("microphone"))?,
                0,
            ),
            Input::Microphone(Some(id)) => (device_by_id(enumerator, id)?, 0),
        };
        let client = open_client(&device, input.channels(), flags, BUFFER_MS)?;
        // SAFETY: the client is initialized for capture.
        let capture = unsafe { client.GetService() }.map_err(win32("IAudioCaptureClient"))?;
        // SAFETY: initialized and not started.
        unsafe { client.Start() }.map_err(win32("IAudioClient::Start"))?;
        Ok(Self {
            client,
            capture,
            id: device_id(&device)?,
        })
    }

    /// Takes the next packet: its time if known, and its samples in `out`.
    fn packet(&self, channels: usize, out: &mut Vec<f32>) -> Result<Option<Option<MonoTime>>, AudioError> {
        // SAFETY: a started capture client.
        if unsafe { self.capture.GetNextPacketSize() }.map_err(win32("GetNextPacketSize"))? == 0 {
            return Ok(None);
        }
        let (mut data, mut frames, mut flags, mut time) = (std::ptr::null_mut(), 0, 0, 0);
        // SAFETY: valid out-pointers; released below.
        unsafe {
            self.capture
                .GetBuffer(&mut data, &mut frames, &mut flags, None, Some(&mut time))
        }
        .map_err(win32("IAudioCaptureClient::GetBuffer"))?;
        let count = frames as usize * channels;
        let flag = |f: i32| flags & f.cast_unsigned() != 0;
        out.clear();
        if data.is_null() || count == 0 || flag(AUDCLNT_BUFFERFLAGS_SILENT.0) {
            out.resize(count, 0.0);
        } else {
            // SAFETY: the packet holds `frames` frames of `channels` floats,
            // valid until it is released.
            out.extend_from_slice(unsafe { std::slice::from_raw_parts(data.cast::<f32>(), count) });
        }
        // SAFETY: gives back exactly what GetBuffer returned.
        unsafe { self.capture.ReleaseBuffer(frames) }.map_err(win32("IAudioCaptureClient::ReleaseBuffer"))?;
        // In units of 100 ns, on the performance counter like `SystemClock`.
        let known = time != 0 && !flag(AUDCLNT_BUFFERFLAGS_TIMESTAMP_ERROR.0);
        Ok(Some(known.then(|| MonoTime::from_nanos(time * 100))))
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        // SAFETY: stopping a client is always allowed.
        let _ = unsafe { self.client.Stop() };
    }
}

/// Records from [`begin`](Self::begin) to [`stop`](Self::stop).
#[derive(Debug)]
pub struct TrackRecorder {
    /// The origin first, then the end.
    times: Option<Sender<MonoTime>>,
    thread: Option<JoinHandle<Result<(), AudioError>>>,
    lost: Arc<AtomicBool>,
    paused: Arc<AtomicBool>,
}

impl TrackRecorder {
    /// Opens the device, which may be slow, and creates the file.
    pub fn prepare(input: Input, path: &Path) -> Result<Self, AudioError> {
        let (times, received) = channel();
        let (ready, opened) = sync_channel(1);
        let lost = Arc::new(AtomicBool::new(false));
        let paused = Arc::new(AtomicBool::new(false));
        let thread = std::thread::Builder::new()
            .name("audio-capture".into())
            .spawn({
                let (lost, paused, path) = (Arc::clone(&lost), Arc::clone(&paused), path.to_path_buf());
                move || {
                    let _com = Com::new();
                    match Worker::new(input, &path, lost, paused) {
                        Ok(worker) => {
                            let _ = ready.send(Ok(()));
                            worker.run(&received)
                        }
                        Err(e) => {
                            let _ = ready.send(Err(e));
                            Ok(())
                        }
                    }
                }
            })
            .map_err(|e| AudioError::Internal(e.to_string()))?;
        opened
            .recv_timeout(OPEN_TIMEOUT)
            .map_err(|_| AudioError::Internal("the sound device did not open in time".into()))??;
        Ok(Self {
            times: Some(times),
            thread: Some(thread),
            lost,
            paused,
        })
    }

    /// `origin` is the start of the recording.
    pub fn begin(&self, origin: MonoTime) {
        if let Some(times) = &self.times {
            // Fails only if the thread is gone: `stop` reports why.
            let _ = times.send(origin);
        }
    }

    /// Writes silence instead of the sound while `paused`.
    pub fn set_paused(&self, paused: bool) {
        self.paused.store(paused, Ordering::Relaxed);
    }

    /// The device is gone, or the file cannot be written any more.
    pub fn is_lost(&self) -> bool {
        self.lost.load(Ordering::Relaxed)
    }

    /// Ends the file at `end`.
    pub fn stop(mut self, end: MonoTime) -> Result<(), AudioError> {
        if let Some(times) = self.times.take() {
            let _ = times.send(end);
        }
        self.join()
    }

    fn join(&mut self) -> Result<(), AudioError> {
        self.thread.take().map_or(Ok(()), |t| {
            t.join()
                .map_err(|_| AudioError::Internal("the sound recording thread panicked".into()))?
        })
    }
}

impl Drop for TrackRecorder {
    fn drop(&mut self) {
        self.times.take();
        let _ = self.join();
    }
}

struct Worker {
    input: Input,
    enumerator: IMMDeviceEnumerator,
    device: Option<Device>,
    file: WavWriter,
    aligner: Aligner,
    lost: Arc<AtomicBool>,
    paused: Arc<AtomicBool>,
    packet: Vec<f32>,
    aligned: Vec<f32>,
}

impl Worker {
    fn new(input: Input, path: &Path, lost: Arc<AtomicBool>, paused: Arc<AtomicBool>) -> Result<Self, AudioError> {
        let enumerator = enumerator()?;
        let device = Device::open(&enumerator, &input)?;
        Ok(Self {
            file: WavWriter::create(path, input.channels())?,
            aligner: Aligner::new(usize::from(input.channels())),
            enumerator,
            device: Some(device),
            input,
            lost,
            paused,
            packet: Vec::new(),
            aligned: Vec::new(),
        })
    }

    fn run(mut self, times: &Receiver<MonoTime>) -> Result<(), AudioError> {
        let Ok(origin) = times.recv() else {
            return Ok(());
        };
        let outcome = self.record(origin, times);
        if outcome.is_err() {
            self.lost.store(true, Ordering::Relaxed);
        }
        outcome
    }

    fn record(&mut self, origin: MonoTime, times: &Receiver<MonoTime>) -> Result<(), AudioError> {
        let (mut synced, mut checked) = (Instant::now(), Instant::now());
        loop {
            let end = match times.recv_timeout(POLL) {
                Ok(end) => Some(end.media_time_since(origin)),
                Err(RecvTimeoutError::Timeout) => None,
                // Dropped without an end: what is written stays.
                Err(RecvTimeoutError::Disconnected) => return self.file.sync(),
            };
            if let Err(e) = self.drain(origin) {
                tracing::warn!("sound device lost ({:?}): {e}", self.input);
                self.device = None;
            }
            let now = SystemClock.now().media_time_since(origin);
            let quiet = end.unwrap_or(MediaTime::from_nanos(now.as_nanos() - LATENESS.as_nanos()));
            self.aligner.fill_to(frame_of(quiet), &mut self.aligned);
            self.file.write(&self.aligned)?;
            self.aligned.clear();
            if end.is_some() {
                return self.file.sync();
            }
            if synced.elapsed() >= SYNC_PERIOD {
                self.file.sync()?;
                synced = Instant::now();
            }
            if checked.elapsed() >= CHECK_PERIOD {
                self.check_device();
                checked = Instant::now();
            }
        }
    }

    fn drain(&mut self, origin: MonoTime) -> Result<(), AudioError> {
        let Some(device) = &self.device else { return Ok(()) };
        let channels = usize::from(self.input.channels());
        while let Some(time) = device.packet(channels, &mut self.packet)? {
            if self.paused.load(Ordering::Relaxed) {
                self.packet.fill(0.0);
            }
            let position = time.map(|t| t.media_time_since(origin).as_secs_f64() * f64::from(SAMPLE_RATE));
            self.aligner.push(position, &self.packet, &mut self.aligned);
        }
        Ok(())
    }

    /// Opens the device again if it was lost, or if another is the default now.
    fn check_device(&mut self) {
        let flow = match &self.input {
            Input::System => Some(eRender),
            Input::Microphone(None) => Some(eCapture),
            Input::Microphone(Some(_)) => None,
        };
        if let (Some(device), Some(flow)) = (&self.device, flow) {
            let now = default_device(&self.enumerator, flow)
                .ok()
                .flatten()
                .and_then(|d| device_id(&d).ok());
            if now.is_some_and(|id| id != device.id) {
                tracing::info!("the default sound device changed ({:?})", self.input);
                self.device = None;
            }
        }
        if self.device.is_none() {
            match Device::open(&self.enumerator, &self.input) {
                Ok(d) => self.device = Some(d),
                Err(e) => tracing::debug!("no sound device yet: {e}"),
            }
        }
        self.lost.store(self.device.is_none(), Ordering::Relaxed);
    }
}
