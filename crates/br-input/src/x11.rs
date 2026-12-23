//! Input recording through the X server.
//!
//! One thread listens to the raw events of the XInput extension, which reach
//! every client whatever has the focus, and to the changes of the pointer's
//! shape. Key presses that are not shortcuts are dropped as soon as they are
//! read and are never stored. Under Wayland, only what goes to applications
//! that use the X server is seen.
//!
//! The place of the text being typed is not recorded on Linux yet.

mod keymap;

use std::collections::HashMap;
use std::os::fd::{AsFd, AsRawFd};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, SyncSender, channel, sync_channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use br_core::{MonoTime, MonotonicClock, PhysicalPoint, PhysicalRect, ScaleFactor};
use br_platform::SystemClock;
use br_platform::x11::Desktop;
use br_project::input_log::{ClockKind, MouseButton};
use br_project::tracks::CursorKind;
use x11rb::protocol::Event;
use x11rb::protocol::xfixes::{ConnectionExt as _, CursorNotifyMask};
use x11rb::protocol::xinput::{ConnectionExt as _, Device, EventMask, XIEventMask};
use x11rb::protocol::xproto::ConnectionExt as _;

use self::keymap::Keymap;
use crate::cursors::{CursorImage, CursorSource};
use crate::keys::{ModifierState, hid_usage, is_shortcut};
use crate::raw::{RawEvent, RawKind};
use crate::recorder::{Files, RING_CAPACITY, WriterThread};
use crate::{GeometrySource, InputError, InputOptions, InputStats};

/// How long the thread waits for an event before it looks at the rest.
const TURN: Duration = Duration::from_millis(8);
/// How often the place of the recorded window is read: it can be dragged.
const WINDOW_PERIOD: Duration = Duration::from_millis(16);
/// Displays move rarely.
const DISPLAY_PERIOD: Duration = Duration::from_secs(1);
/// One notch of a wheel, in the unit of `input.bin`.
const NOTCH: i16 = 120;

/// A running input recording. Stop it with [`stop`](Self::stop).
#[derive(Debug)]
pub struct InputRecorder {
    thread: Option<JoinHandle<()>>,
    stop: Arc<AtomicBool>,
    writer: WriterThread,
}

impl InputRecorder {
    pub fn start(options: InputOptions) -> Result<Self, InputError> {
        let files = Files::create(&options, ClockKind::Monotonic)?;
        let (ring, consumer) = rtrb::RingBuffer::new(RING_CAPACITY);
        let dropped = Arc::new(AtomicU64::new(0));
        let stop = Arc::new(AtomicBool::new(false));
        let (ready, opened) = sync_channel(1);
        let (shapes, received) = channel();
        let thread = std::thread::Builder::new()
            .name("input-x11".into())
            .spawn({
                let (dropped, stop) = (Arc::clone(&dropped), Arc::clone(&stop));
                let geometry = options.geometry.clone();
                move || run(ring, dropped, geometry.as_ref(), shapes, &ready, &stop)
            })
            .map_err(|e| InputError::Thread(e.to_string()))?;
        let scale = opened
            .recv()
            .map_err(|_| InputError::Thread("the input thread exited during setup".into()))?
            .map_err(InputError::Hooks)?;
        // No caret thread: this channel is closed from the start.
        let (_, carets) = channel();
        let source = X11Cursors {
            received,
            shapes: HashMap::new(),
            scale,
        };
        let writer = WriterThread::start(options, files, consumer, dropped, carets, source)?;
        Ok(Self {
            thread: Some(thread),
            stop,
            writer,
        })
    }

    /// While `paused`, only where the pointer is and what it looks like are
    /// kept: it must be right when the recording goes on.
    pub fn set_paused(&self, paused: bool) {
        self.writer.set_paused(paused);
    }

    /// Stops listening, writes everything still buffered and makes the files durable.
    pub fn stop(mut self) -> Result<InputStats, InputError> {
        self.shutdown()
    }

    fn shutdown(&mut self) -> Result<InputStats, InputError> {
        self.stop.store(true, Ordering::Release);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
        self.writer.stop()
    }
}

impl Drop for InputRecorder {
    fn drop(&mut self) {
        if self.writer.is_running() {
            let _ = self.shutdown();
        }
    }
}

/// A shape of the pointer, sent before the event that names it.
struct Shape {
    serial: usize,
    kind: CursorKind,
    image: CursorImage,
}

struct X11Cursors {
    received: Receiver<Shape>,
    shapes: HashMap<usize, (CursorKind, Option<CursorImage>)>,
    scale: ScaleFactor,
}

impl CursorSource for X11Cursors {
    fn kind(&mut self, handle: usize) -> CursorKind {
        for s in self.received.try_iter() {
            self.shapes.insert(s.serial, (s.kind, Some(s.image)));
        }
        self.shapes.get(&handle).map_or(CursorKind::Custom, |(kind, _)| *kind)
    }

    fn capture(&mut self, handle: usize) -> Option<CursorImage> {
        // Asked for once.
        self.shapes.get_mut(&handle)?.1.take()
    }

    fn scale_at(&self, _: PhysicalPoint) -> ScaleFactor {
        self.scale
    }
}

/// Everything the input thread keeps.
struct Listener {
    desktop: Desktop,
    keymap: Keymap,
    ring: rtrb::Producer<RawEvent>,
    dropped: Arc<AtomicU64>,
    shapes: Sender<Shape>,
    sent: Vec<usize>,
    modifiers: ModifierState,
    position: (i32, i32),
    /// Key of the shortcut being held, to ignore keyboard auto-repeat.
    held_shortcut: Option<u8>,
    cursor: Option<(usize, bool)>,
    geometry: Option<(PhysicalRect, ScaleFactor)>,
}

type Failure = Box<dyn std::error::Error>;

fn run(
    ring: rtrb::Producer<RawEvent>,
    dropped: Arc<AtomicU64>,
    geometry: Option<&GeometrySource>,
    shapes: Sender<Shape>,
    ready: &SyncSender<Result<ScaleFactor, String>>,
    stop: &AtomicBool,
) {
    let mut listener = match Listener::open(ring, dropped, shapes) {
        Ok(l) => l,
        Err(e) => {
            let _ = ready.send(Err(e.to_string()));
            return;
        }
    };
    let _ = ready.send(Ok(listener.desktop.scale()));
    let period = match geometry {
        Some(GeometrySource::Window(_)) => WINDOW_PERIOD,
        _ => DISPLAY_PERIOD,
    };
    let mut look = Instant::now();
    while !stop.load(Ordering::Acquire) {
        if Instant::now() >= look {
            look = Instant::now() + period;
            listener.follow(geometry);
        }
        if let Err(e) = listener.turn() {
            // The recording goes on: what is on the screen matters more.
            tracing::warn!("the X server stopped giving input: {e}");
            return;
        }
    }
}

impl Listener {
    fn open(ring: rtrb::Producer<RawEvent>, dropped: Arc<AtomicU64>, shapes: Sender<Shape>) -> Result<Self, Failure> {
        let desktop = Desktop::open()?;
        let connection = desktop.connection();
        let root = desktop.root();
        // Raw events reach every client since version 2.1.
        connection.xinput_xi_query_version(2, 2)?.reply()?;
        let mask = XIEventMask::RAW_MOTION
            | XIEventMask::RAW_BUTTON_PRESS
            | XIEventMask::RAW_BUTTON_RELEASE
            | XIEventMask::RAW_KEY_PRESS
            | XIEventMask::RAW_KEY_RELEASE;
        let masks = [EventMask {
            deviceid: Device::ALL_MASTER.into(),
            mask: vec![mask],
        }];
        connection.xinput_xi_select_events(root, &masks)?.check()?;
        connection.xfixes_query_version(5, 0)?.reply()?;
        connection
            .xfixes_select_cursor_input(root, CursorNotifyMask::DISPLAY_CURSOR)?
            .check()?;
        let mut listener = Self {
            keymap: Keymap::read(connection)?,
            desktop,
            ring,
            dropped,
            shapes,
            sent: Vec::new(),
            modifiers: ModifierState::default(),
            position: (0, 0),
            held_shortcut: None,
            cursor: None,
            geometry: None,
        };
        let now = SystemClock.now();
        listener.locate()?;
        listener.push(now, RawKind::Move);
        listener.look_at_cursor(now)?;
        Ok(listener)
    }

    /// A full ring drops the event and counts it.
    fn push(&mut self, time: MonoTime, kind: RawKind) {
        let event = RawEvent {
            time,
            x: self.position.0,
            y: self.position.1,
            modifiers: self.modifiers.modifiers().0,
            kind,
        };
        if self.ring.push(event).is_err() {
            self.dropped.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// Where the pointer is. Raw events do not say.
    fn locate(&mut self) -> Result<bool, Failure> {
        let reply = self.desktop.connection().query_pointer(self.desktop.root())?.reply()?;
        let position = (i32::from(reply.root_x), i32::from(reply.root_y));
        Ok(std::mem::replace(&mut self.position, position) != position)
    }

    /// Waits for events, at most [`TURN`], and handles all there are.
    fn turn(&mut self) -> Result<(), Failure> {
        use x11rb::connection::Connection as _;
        let mut next = self.desktop.connection().poll_for_event()?;
        if next.is_none() {
            wait_readable(self.desktop.connection().stream().as_fd().as_raw_fd());
            next = self.desktop.connection().poll_for_event()?;
        }
        let Some(first) = next else {
            // Programs can move the pointer without any event.
            let now = SystemClock.now();
            if self.locate()? {
                self.push(now, RawKind::PolledMove);
            }
            return Ok(());
        };
        // All of them happened within a turn: one time and one place.
        let now = SystemClock.now();
        if self.locate()? {
            self.push(now, RawKind::Move);
        }
        let mut event = Some(first);
        while let Some(e) = event {
            self.handle(now, &e)?;
            event = self.desktop.connection().poll_for_event()?;
        }
        Ok(())
    }

    fn handle(&mut self, now: MonoTime, event: &Event) -> Result<(), Failure> {
        match event {
            Event::XinputRawButtonPress(e) => self.button(now, e.detail, true),
            Event::XinputRawButtonRelease(e) => self.button(now, e.detail, false),
            Event::XinputRawKeyPress(e) => self.key(now, e.detail, true),
            Event::XinputRawKeyRelease(e) => self.key(now, e.detail, false),
            Event::XfixesCursorNotify(_) => self.look_at_cursor(now)?,
            Event::MappingNotify(_) => self.keymap = Keymap::read(self.desktop.connection())?,
            _ => {}
        }
        Ok(())
    }

    fn button(&mut self, now: MonoTime, number: u32, down: bool) {
        let button = match number {
            1 => MouseButton::Left,
            2 => MouseButton::Middle,
            3 => MouseButton::Right,
            8 => MouseButton::Back,
            9 => MouseButton::Forward,
            // A wheel is four buttons, pressed once per notch.
            4..=7 => {
                if down {
                    self.push(
                        now,
                        RawKind::Wheel {
                            delta: if matches!(number, 4 | 7) { NOTCH } else { -NOTCH },
                            horizontal: number >= 6,
                        },
                    );
                }
                return;
            }
            _ => return,
        };
        self.push(now, RawKind::Button { button, down });
    }

    fn key(&mut self, now: MonoTime, code: u32, down: bool) {
        let Ok(code) = u8::try_from(code) else { return };
        // Typed text stops here: only shortcuts go further.
        let Some(key) = self.keymap.virtual_key(code) else {
            return;
        };
        if self.modifiers.update(key, down) {
            return;
        }
        if !down {
            if self.held_shortcut == Some(code) {
                self.held_shortcut = None;
            }
        } else if is_shortcut(self.modifiers, key) && self.held_shortcut != Some(code) {
            self.held_shortcut = Some(code);
            self.push(now, RawKind::Shortcut { key: hid_usage(key) });
        }
    }

    fn look_at_cursor(&mut self, now: MonoTime) -> Result<(), Failure> {
        let reply = self.desktop.connection().xfixes_get_cursor_image_and_name()?.reply()?;
        let serial = usize::try_from(reply.cursor_serial)?;
        let visible = reply.cursor_image.iter().any(|argb| argb >> 24 != 0);
        if visible && !self.sent.contains(&serial) {
            self.sent.push(serial);
            // The writer is over only when this thread is.
            let _ = self.shapes.send(Shape {
                serial,
                kind: cursor_kind(&String::from_utf8_lossy(&reply.name)),
                image: CursorImage {
                    width: reply.width.into(),
                    height: reply.height.into(),
                    hotspot: [reply.xhot.into(), reply.yhot.into()],
                    rgba: reply.cursor_image.iter().flat_map(|&p| straight(p)).collect(),
                },
            });
        }
        if self.cursor != Some((serial, visible)) {
            self.cursor = Some((serial, visible));
            self.push(
                now,
                RawKind::Cursor {
                    handle: serial,
                    visible,
                },
            );
        }
        Ok(())
    }

    /// The place of what is recorded, with the pointer at the same moment.
    fn follow(&mut self, source: Option<&GeometrySource>) {
        let now = SystemClock.now();
        let current = match source {
            Some(GeometrySource::Window(id)) => self.desktop.window_geometry(*id),
            Some(GeometrySource::Display(id)) => self.desktop.display_geometry(id),
            None => None,
        };
        // A minimized window has no geometry: it keeps its last one.
        if let Some((rect, scale)) = current
            && self.geometry != Some((rect, scale))
        {
            self.geometry = Some((rect, scale));
            self.push(now, RawKind::Geometry { rect, scale });
        }
    }
}

fn wait_readable(fd: libc::c_int) {
    let mut poll = libc::pollfd {
        fd,
        events: libc::POLLIN,
        revents: 0,
    };
    let milliseconds = libc::c_int::try_from(TURN.as_millis()).unwrap_or(1);
    // SAFETY: one valid `pollfd`; the connection stays open meanwhile.
    let _ = unsafe { libc::poll(&raw mut poll, 1, milliseconds) };
}

/// X11 multiplies the colours by the opacity; PNG files do not.
fn straight(argb: u32) -> [u8; 4] {
    let [alpha, colour @ ..] = argb.to_be_bytes();
    let [r, g, b] = colour.map(|c| {
        let v = (u32::from(c) * 255 + u32::from(alpha) / 2)
            .checked_div(alpha.into())
            .unwrap_or(0);
        u8::try_from(v).unwrap_or(u8::MAX)
    });
    [r, g, b, alpha]
}

/// Cursor themes use the names of CSS, or older ones.
fn cursor_kind(name: &str) -> CursorKind {
    match name {
        "default" | "left_ptr" | "arrow" | "top_left_arrow" => CursorKind::Arrow,
        "text" | "xterm" | "ibeam" => CursorKind::Text,
        "pointer" | "hand" | "hand1" | "hand2" | "pointing_hand" => CursorKind::Pointer,
        "wait" | "watch" => CursorKind::Wait,
        "progress" | "left_ptr_watch" | "half-busy" => CursorKind::Progress,
        "crosshair" | "cross" | "tcross" => CursorKind::Crosshair,
        "move" | "fleur" | "all-scroll" | "size_all" => CursorKind::Move,
        "not-allowed" | "no-drop" | "crossed_circle" | "forbidden" => CursorKind::NotAllowed,
        "help" | "question_arrow" | "whats_this" => CursorKind::Help,
        "ns-resize" | "n-resize" | "s-resize" | "row-resize" | "sb_v_double_arrow" | "v_double_arrow" | "size_ver"
        | "split_v" | "top_side" | "bottom_side" => CursorKind::ResizeNs,
        "ew-resize" | "e-resize" | "w-resize" | "col-resize" | "sb_h_double_arrow" | "h_double_arrow" | "size_hor"
        | "split_h" | "left_side" | "right_side" => CursorKind::ResizeEw,
        "nwse-resize" | "nw-resize" | "se-resize" | "size_fdiag" | "top_left_corner" | "bottom_right_corner" => {
            CursorKind::ResizeNwse
        }
        "nesw-resize" | "ne-resize" | "sw-resize" | "size_bdiag" | "top_right_corner" | "bottom_left_corner" => {
            CursorKind::ResizeNesw
        }
        _ => CursorKind::Custom,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_are_no_longer_multiplied_by_the_opacity() {
        assert_eq!(straight(0xFF10_2030), [0x10, 0x20, 0x30, 0xFF]);
        assert_eq!(straight(0x8080_4000), [255, 128, 0, 0x80]);
        assert_eq!(straight(0), [0; 4]);
    }

    #[test]
    fn the_names_of_the_themes_are_known() {
        assert_eq!(cursor_kind("left_ptr"), CursorKind::Arrow);
        assert_eq!(cursor_kind("hand2"), CursorKind::Pointer);
        assert_eq!(cursor_kind("xterm"), CursorKind::Text);
        assert_eq!(cursor_kind(""), CursorKind::Custom);
    }
}
