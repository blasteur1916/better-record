//! Windows input recording.
//!
//! ```text
//! hook thread (hooks + cursor poll) ──lock-free ring──► writer thread ──► input.bin
//!                                                           ├──► cursors/*.png, cursors/index.json
//!                                                           └──► geometry.json
//! ```

mod cursors;
mod hooks;

use std::fs::File;
use std::io::BufWriter;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::sync_channel;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use br_core::{MediaTime, MonotonicClock, PhysicalPoint, PhysicalRect, ScaleFactor};
use br_platform::{SystemClock, qpc};
use br_project::input_log::{
    Appended, Buttons, ClockKind, Header, InputEvent, InputKind, InputLogWriter, Modifiers, MouseButton,
};
use br_project::tracks::{GeometryChange, GeometryTrack};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostThreadMessageW, WM_QUIT};

use self::cursors::CursorCache;
use self::hooks::{RawEvent, RawKind};
use crate::merge::Merger;
use crate::{GeometrySource, HIDDEN_CURSOR, InputError, InputOptions, InputStats};

/// Events between the hook thread and the writer: minutes of 1000 Hz mouse
/// input, far more than the writer ever lets accumulate.
const RING_CAPACITY: usize = 32_768;
/// How often the writer drains the ring.
const DRAIN_PERIOD: Duration = Duration::from_millis(4);
/// How long events wait in the merge buffer for older ones.
const MERGE_WINDOW: MediaTime = MediaTime::from_nanos(30_000_000);
const MERGE_CAPACITY: usize = 8_192;
/// How often the captured window or display geometry is checked.
const GEOMETRY_PERIOD: Duration = Duration::from_millis(50);

/// A running input recording. Stop it with [`stop`](Self::stop).
#[derive(Debug)]
pub struct InputRecorder {
    hook_thread: Option<JoinHandle<()>>,
    hook_thread_id: u32,
    writer: Option<JoinHandle<Result<InputStats, InputError>>>,
    stop: Arc<AtomicBool>,
}

impl InputRecorder {
    pub fn start(options: InputOptions) -> Result<Self, InputError> {
        std::fs::create_dir_all(&options.paths.cursor_dir).map_err(|e| InputError::Io {
            path: options.paths.cursor_dir.clone(),
            source: e,
        })?;
        let file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&options.paths.events)
            .map_err(|e| InputError::Io {
                path: options.paths.events.clone(),
                source: e,
            })?;
        let log = InputLogWriter::new(
            BufWriter::new(file),
            Header {
                clock: ClockKind::QueryPerformanceCounter,
                origin: options.origin,
            },
        )?;

        let (producer, consumer) = rtrb::RingBuffer::new(RING_CAPACITY);
        let dropped = Arc::new(AtomicU64::new(0));
        let (ready_tx, ready_rx) = sync_channel(1);
        let hook_thread = std::thread::Builder::new()
            .name("input-hooks".into())
            .spawn({
                let dropped = Arc::clone(&dropped);
                move || hooks::run(producer, dropped, &ready_tx)
            })
            .map_err(|e| InputError::Thread(e.to_string()))?;
        let hook_thread_id = ready_rx
            .recv()
            .map_err(|_| InputError::Thread("the hook thread exited during setup".into()))?
            .map_err(InputError::Hooks)?;

        let stop = Arc::new(AtomicBool::new(false));
        let writer = std::thread::Builder::new()
            .name("input-writer".into())
            .spawn({
                let stop = Arc::clone(&stop);
                move || Writer::new(options, log, consumer, dropped).run(&stop)
            })
            .map_err(|e| InputError::Thread(e.to_string()))?;
        Ok(Self {
            hook_thread: Some(hook_thread),
            hook_thread_id,
            writer: Some(writer),
            stop,
        })
    }

    /// Stops the hooks, writes everything still buffered and makes the files durable.
    pub fn stop(mut self) -> Result<InputStats, InputError> {
        self.shutdown()
    }

    fn shutdown(&mut self) -> Result<InputStats, InputError> {
        if let Some(t) = self.hook_thread.take() {
            // SAFETY: posts to the hook thread's queue; it leaves its loop on WM_QUIT.
            let _ = unsafe { PostThreadMessageW(self.hook_thread_id, WM_QUIT, WPARAM(0), LPARAM(0)) };
            let _ = t.join();
        }
        self.stop.store(true, Ordering::Release);
        match self.writer.take() {
            Some(w) => w
                .join()
                .map_err(|_| InputError::Thread("the writer thread panicked".into()))?,
            None => Err(InputError::Thread("already stopped".into())),
        }
    }
}

impl Drop for InputRecorder {
    fn drop(&mut self) {
        if self.writer.is_some() {
            let _ = self.shutdown();
        }
    }
}

struct Writer {
    options: InputOptions,
    log: InputLogWriter<BufWriter<File>>,
    ring: rtrb::Consumer<RawEvent>,
    ring_dropped: Arc<AtomicU64>,
    merger: Merger,
    cursors: CursorCache,
    geometry: GeometryTrack,
    geometry_dirty: bool,
    last_geometry: Option<(PhysicalRect, ScaleFactor)>,
    buttons: Buttons,
    cursor_id: u16,
    stats: InputStats,
}

impl Writer {
    fn new(
        options: InputOptions,
        log: InputLogWriter<BufWriter<File>>,
        ring: rtrb::Consumer<RawEvent>,
        ring_dropped: Arc<AtomicU64>,
    ) -> Self {
        let cursors = CursorCache::new(
            options.paths.cursor_dir.clone(),
            options.paths.cursor_dir_in_bundle.clone(),
        );
        Self {
            options,
            log,
            ring,
            ring_dropped,
            merger: Merger::new(MERGE_WINDOW, MERGE_CAPACITY),
            cursors,
            geometry: GeometryTrack::default(),
            geometry_dirty: false,
            last_geometry: None,
            buttons: Buttons::default(),
            cursor_id: HIDDEN_CURSOR,
            stats: InputStats::default(),
        }
    }

    fn run(mut self, stop: &AtomicBool) -> Result<InputStats, InputError> {
        let mut next_flush = Instant::now() + self.options.flush_interval;
        let mut next_geometry = Instant::now();
        while !stop.load(Ordering::Acquire) {
            self.drain_ring()?;
            let now = self.now();
            self.release(now, false)?;
            if Instant::now() >= next_geometry {
                self.poll_geometry(now);
                next_geometry += GEOMETRY_PERIOD;
            }
            if Instant::now() >= next_flush {
                self.flush(false)?;
                next_flush += self.options.flush_interval;
            }
            std::thread::sleep(DRAIN_PERIOD);
        }
        // The hook thread has exited: whatever is in the ring is final.
        self.drain_ring()?;
        self.release(self.now(), true)?;
        self.flush(true)?;
        self.stats.ring_overflows = self.ring_dropped.load(Ordering::Relaxed);
        self.stats.late_events = self.merger.late_events();
        self.stats.cursor_shapes = self.cursors.shapes() as u64;
        self.stats.cursor_images = self.cursors.exported();
        Ok(self.stats)
    }

    fn now(&self) -> MediaTime {
        SystemClock.now().media_time_since(self.options.origin)
    }

    fn drain_ring(&mut self) -> Result<(), InputError> {
        while let Ok(raw) = self.ring.pop() {
            if let Some(event) = self.convert(&raw)? {
                self.merger.push(event);
            }
        }
        Ok(())
    }

    /// Turns a raw hook event into a log record, tracking button and cursor state.
    fn convert(&mut self, raw: &RawEvent) -> Result<Option<InputEvent>, InputError> {
        let time = qpc::ticks_to_mono(raw.qpc).media_time_since(self.options.origin);
        let (kind, data) = match raw.kind {
            RawKind::Move => (InputKind::Move, 0),
            RawKind::PolledMove => {
                self.stats.polled_moves += 1;
                (InputKind::Move, 0)
            }
            RawKind::Button { button, down } => {
                let bit = 1u8 << button as u8;
                self.buttons.0 = if down {
                    self.buttons.0 | bit
                } else {
                    self.buttons.0 & !bit
                };
                (
                    if down { InputKind::Press } else { InputKind::Release },
                    button_code(button),
                )
            }
            RawKind::Wheel { delta, horizontal } => (
                if horizontal {
                    InputKind::HorizontalWheel
                } else {
                    InputKind::Wheel
                },
                i32::from(delta),
            ),
            RawKind::Shortcut { key } => (InputKind::Shortcut, crate::keys::hid_usage(key)),
            RawKind::Cursor { handle, visible } => {
                let id = self
                    .cursors
                    .resolve(handle, visible, PhysicalPoint::new(raw.x, raw.y))?;
                if id == self.cursor_id {
                    return Ok(None);
                }
                self.cursor_id = id;
                (InputKind::CursorShape, 0)
            }
        };
        Ok(Some(InputEvent {
            time,
            kind,
            buttons: self.buttons,
            modifiers: Modifiers(raw.modifiers),
            cursor_id: self.cursor_id,
            x: raw.x as f32,
            y: raw.y as f32,
            data,
        }))
    }

    fn release(&mut self, now: MediaTime, everything: bool) -> Result<(), InputError> {
        let mut ready = Vec::new();
        if everything {
            self.merger.drain(&mut |e| ready.push(e));
        } else {
            self.merger.release(now, &mut |e| ready.push(e));
        }
        for event in &ready {
            match self.log.append(event)? {
                Appended::Written => self.stats.events_written += 1,
                Appended::SkippedBeforeOrigin => self.stats.events_before_origin += 1,
            }
        }
        Ok(())
    }

    /// Records where the captured window or display is, when it moves,
    /// resizes or changes DPI. A minimized window keeps its last geometry.
    fn poll_geometry(&mut self, now: MediaTime) {
        let current = match &self.options.geometry {
            Some(GeometrySource::Window(id)) => br_platform::win32::window_geometry(*id),
            Some(GeometrySource::Display(id)) => br_platform::win32::display_geometry(id),
            None => None,
        };
        if let Some((rect, scale)) = current
            && self.last_geometry != Some((rect, scale))
        {
            self.last_geometry = Some((rect, scale));
            let time = if now.is_negative() { MediaTime::ZERO } else { now };
            let time = self.geometry.changes.last().map_or(time, |l| time.max(l.time));
            self.geometry.changes.push(GeometryChange { time, rect, scale });
            self.geometry_dirty = true;
            self.stats.geometry_changes += 1;
        }
    }

    /// Hands buffered events to the OS (crash-safe: `input.bin` tolerates a
    /// torn last record) and rewrites changed JSON side files atomically.
    /// The final flush also makes the log durable.
    fn flush(&mut self, last: bool) -> Result<(), InputError> {
        if last {
            self.log.sync()?;
        } else {
            self.log.flush()?;
        }
        if let Some(index) = self.cursors.take_dirty_index() {
            let json = serde_json::to_vec_pretty(index).map_err(|e| InputError::Invalid(e.to_string()))?;
            br_project::write_atomically(&self.options.paths.cursor_index, &json)?;
        }
        if std::mem::take(&mut self.geometry_dirty) {
            let json = serde_json::to_vec_pretty(&self.geometry).map_err(|e| InputError::Invalid(e.to_string()))?;
            br_project::write_atomically(&self.options.paths.geometry, &json)?;
        }
        self.stats.flushes += 1;
        Ok(())
    }
}

fn button_code(button: MouseButton) -> i32 {
    button as i32
}
