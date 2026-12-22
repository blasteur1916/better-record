//! The recording's clicks and shortcuts, as the timeline and the events
//! panel show them.

use br_core::MediaTime;
use br_project::input_log::{InputEvent, InputKind, Modifiers};

use crate::dto::{TimelineEvent, TimelineEventKind, ms};

/// Presses and shortcuts of `events`, in time order. Presses for which
/// `in_picture` is false (outside the recorded window, so not visible in the
/// video) are left out.
pub fn timeline(events: &[InputEvent], in_picture: impl Fn(&InputEvent) -> bool) -> Vec<TimelineEvent> {
    events
        .iter()
        .filter_map(|e| match e.kind {
            InputKind::Press if in_picture(e) => Some(TimelineEvent {
                time_ms: ms(e.time),
                kind: TimelineEventKind::Click,
                label: button_name(e.data).to_owned(),
            }),
            InputKind::Shortcut => Some(TimelineEvent {
                time_ms: ms(e.time),
                kind: TimelineEventKind::Shortcut,
                label: shortcut_label(e.modifiers, e.data),
            }),
            _ => None,
        })
        .collect()
}

/// `events` (in time order) with the texts typed in `typing`.
pub fn with_typing(mut events: Vec<TimelineEvent>, typing: &[(MediaTime, MediaTime)]) -> Vec<TimelineEvent> {
    events.extend(typing.iter().map(|(start, _)| TimelineEvent {
        time_ms: ms(*start),
        kind: TimelineEventKind::Typing,
        label: "Typing".to_owned(),
    }));
    events.sort_by_key(|e| e.time_ms);
    events
}

fn button_name(code: i32) -> &'static str {
    match code {
        0 => "Left click",
        1 => "Right click",
        2 => "Middle click",
        3 => "Back button",
        4 => "Forward button",
        _ => "Click",
    }
}

/// `Ctrl+Shift+S`, from the modifiers held and the key's USB HID usage.
pub fn shortcut_label(modifiers: Modifiers, usage: i32) -> String {
    let m = modifiers.0;
    let held = |bits: u16| m & bits != 0;
    let mut parts: Vec<String> = Vec::new();
    if held(Modifiers::LEFT_CTRL | Modifiers::RIGHT_CTRL) {
        parts.push("Ctrl".into());
    }
    if held(Modifiers::LEFT_ALT) {
        parts.push("Alt".into());
    }
    if held(Modifiers::LEFT_SHIFT | Modifiers::RIGHT_SHIFT) {
        parts.push("Shift".into());
    }
    if held(Modifiers::LEFT_META | Modifiers::RIGHT_META) {
        parts.push("Win".into());
    }
    parts.push(key_name(usage));
    parts.join("+")
}

/// The name of a USB HID keyboard usage (page 0x07).
pub fn key_name(usage: i32) -> String {
    let letter = |base: i32, first: u8| char::from(first + u8::try_from(usage - base).unwrap_or(0)).to_string();
    match usage {
        0x04..=0x1D => letter(0x04, b'A'),
        0x1E..=0x26 => letter(0x1E, b'1'),
        0x27 => "0".into(),
        0x3A..=0x45 => format!("F{}", usage - 0x3A + 1),
        0x68..=0x73 => format!("F{}", usage - 0x68 + 13),
        _ => named(usage).map_or_else(|| format!("Key {usage:#04x}"), str::to_owned),
    }
}

fn named(usage: i32) -> Option<&'static str> {
    Some(match usage {
        0x28 => "Enter",
        0x29 => "Esc",
        0x2A => "Backspace",
        0x2B => "Tab",
        0x2C => "Space",
        0x2D => "-",
        0x2E => "=",
        0x2F => "[",
        0x30 => "]",
        0x31 => "\\",
        0x33 => ";",
        0x34 => "'",
        0x35 => "`",
        0x36 => ",",
        0x37 => ".",
        0x38 => "/",
        0x46 => "PrtSc",
        0x48 => "Pause",
        0x49 => "Insert",
        0x4A => "Home",
        0x4B => "PgUp",
        0x4C => "Delete",
        0x4D => "End",
        0x4E => "PgDn",
        0x4F => "Right",
        0x50 => "Left",
        0x51 => "Down",
        0x52 => "Up",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use br_core::MediaTime;
    use br_project::input_log::Buttons;

    use super::*;

    #[test]
    fn shortcut_labels() {
        let ctrl_shift = Modifiers(Modifiers::LEFT_CTRL | Modifiers::RIGHT_SHIFT);
        assert_eq!(shortcut_label(ctrl_shift, 0x16), "Ctrl+Shift+S");
        assert_eq!(shortcut_label(Modifiers(Modifiers::LEFT_META), 0x07), "Win+D");
        assert_eq!(shortcut_label(Modifiers::default(), 0x29), "Esc");
        assert_eq!(shortcut_label(Modifiers::default(), 0x45), "F12");
        assert_eq!(shortcut_label(Modifiers::default(), 0x68), "F13");
        assert_eq!(shortcut_label(Modifiers(Modifiers::LEFT_CTRL), 0x27), "Ctrl+0");
        assert_eq!(key_name(0x99), "Key 0x99");
    }

    #[test]
    fn only_presses_and_shortcuts_reach_the_timeline() {
        let event = |ms_: i64, kind, data| InputEvent {
            time: MediaTime::from_nanos(ms_ * 1_000_000),
            kind,
            buttons: Buttons::default(),
            modifiers: Modifiers(Modifiers::LEFT_CTRL),
            cursor_id: 0,
            x: 0.0,
            y: 0.0,
            data,
        };
        let events = [
            event(10, InputKind::Move, 0),
            event(20, InputKind::Press, 1),
            event(25, InputKind::Release, 1),
            event(30, InputKind::Press, 0),
            event(40, InputKind::Shortcut, 0x1D),
        ];
        // The press at 30 ms is outside the recorded window.
        let t = timeline(&events, |e| e.time.as_nanos() != 30_000_000);
        assert_eq!(t.len(), 2);
        assert_eq!((t[0].time_ms, t[0].label.as_str()), (20, "Right click"));
        assert_eq!((t[1].time_ms, t[1].label.as_str()), (40, "Ctrl+Z"));
    }
}
