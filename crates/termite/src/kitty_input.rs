//! A byte-stream decoder for terminal input while the Kitty keyboard
//! protocol reports every key as an escape code.
//!
//! Crossterm 0.29 parses Kitty `CSI … u` key reports but drops their third
//! field, the associated text (progressive enhancement flag 16). Without it a
//! key reports its base-layout code, so Shift, AltGr and dead-key results are
//! wrong. When a live session uses key phases, Termite requests flag 16 and
//! reads the terminal bytes itself through this decoder:
//!
//! - a key press or repeat whose associated text is one scalar becomes that
//!   [`crate::KeySymbol::Character`], and longer text becomes
//!   [`InteractionInput::Text`];
//! - plain UTF-8 text between escape codes (input-method commits, which
//!   Kitty-protocol terminals still send as text) becomes one key press per
//!   scalar, as Crossterm reports it, so editors merge the clusters and
//!   character bindings keep working;
//! - the other reports the session requests (SGR mouse, bracketed paste,
//!   focus, functional keys) decode as Crossterm would decode them.
//!
//! The decoder is pure, so recorded byte streams test it on every platform.

use std::collections::VecDeque;

use crossterm::event::{
    Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MediaKeyCode, ModifierKeyCode,
    MouseButton, MouseEvent, MouseEventKind,
};

use crate::InteractionInput;

const ESC: u8 = 0x1b;
const PASTE_END: &[u8] = b"\x1b[201~";

/// Incremental decoder state: bytes of an incomplete report and an open
/// bracketed paste.
#[derive(Debug, Default)]
pub(crate) struct Decoder {
    buffer: Vec<u8>,
    paste: bool,
}

/// One decoded step.
enum Step {
    /// More bytes are needed to finish the report at the start of the buffer.
    Incomplete,
    /// `usize` bytes were consumed, producing the inputs.
    Consumed(usize, Option<InteractionInput>),
}

impl Decoder {
    /// Decode `bytes` after the bytes of earlier calls, appending complete
    /// inputs to `out`. An incomplete report stays buffered.
    pub(crate) fn feed(&mut self, bytes: &[u8], out: &mut VecDeque<InteractionInput>) {
        self.buffer.extend_from_slice(bytes);
        let mut start = 0;
        while start < self.buffer.len() {
            match self.step(start) {
                Step::Incomplete => break,
                Step::Consumed(length, input) => {
                    start += length;
                    out.extend(input);
                }
            }
        }
        self.buffer.drain(..start);
    }

    /// Whether the buffer holds only a lone Escape byte, which is the
    /// Escape key when no further byte follows it right away.
    pub(crate) fn pending_escape(&self) -> bool {
        !self.paste && self.buffer == [ESC]
    }

    /// Report a buffered lone Escape byte as the Escape key.
    pub(crate) fn flush_escape(&mut self, out: &mut VecDeque<InteractionInput>) {
        if self.pending_escape() {
            self.buffer.clear();
            out.push_back(key(KeyCode::Esc, KeyModifiers::NONE, KeyEventKind::Press));
        }
    }

    fn step(&mut self, start: usize) -> Step {
        let bytes = &self.buffer[start..];
        if self.paste {
            return match find(bytes, PASTE_END) {
                Some(end) => {
                    self.paste = false;
                    let text = String::from_utf8_lossy(&bytes[..end]).into_owned();
                    Step::Consumed(
                        end + PASTE_END.len(),
                        Some(InteractionInput::Paste { text }),
                    )
                }
                None => Step::Incomplete,
            };
        }
        match bytes[0] {
            ESC => self.escape(start),
            byte if byte < 0x20 || byte == 0x7f => {
                Step::Consumed(1, Some(control(byte, KeyModifiers::NONE)))
            }
            _ => text_run(bytes),
        }
    }

    fn escape(&mut self, start: usize) -> Step {
        let bytes = &self.buffer[start..];
        let Some(&next) = bytes.get(1) else {
            return Step::Incomplete;
        };
        match next {
            b'[' => self.csi(start),
            b'O' => match bytes.get(2) {
                None => Step::Incomplete,
                Some(&last) => Step::Consumed(3, ss3(last)),
            },
            ESC => Step::Consumed(
                1,
                Some(key(KeyCode::Esc, KeyModifiers::NONE, KeyEventKind::Press)),
            ),
            byte if byte < 0x20 || byte == 0x7f => {
                Step::Consumed(2, Some(control(byte, KeyModifiers::ALT)))
            }
            _ => match first_char(&bytes[1..]) {
                Some(Ok((value, length))) => Step::Consumed(
                    1 + length,
                    Some(key(
                        KeyCode::Char(value),
                        KeyModifiers::ALT,
                        KeyEventKind::Press,
                    )),
                ),
                Some(Err(())) => Step::Consumed(2, None),
                None => Step::Incomplete,
            },
        }
    }

    fn csi(&mut self, start: usize) -> Step {
        let bytes = &self.buffer[start..];
        // X10 mouse reports carry three raw bytes; the session asks for SGR.
        if bytes.get(2) == Some(&b'M') {
            return if bytes.len() < 6 {
                Step::Incomplete
            } else {
                Step::Consumed(6, None)
            };
        }
        let mut index = 2;
        while let Some(&byte) = bytes.get(index) {
            match byte {
                0x20..=0x3f => index += 1,
                0x40..=0x7e => {
                    let parameters = std::str::from_utf8(&bytes[2..index]).unwrap_or("");
                    let input = csi_input(parameters, byte);
                    if parameters == "200" && byte == b'~' {
                        self.paste = true;
                    }
                    return Step::Consumed(index + 1, input);
                }
                // A malformed report: drop it up to the offending byte.
                _ => return Step::Consumed(index, None),
            }
        }
        Step::Incomplete
    }
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

/// The first UTF-8 scalar of `bytes` and its length, an error for an
/// invalid leading byte, or `None` when the scalar is incomplete.
fn first_char(bytes: &[u8]) -> Option<Result<(char, usize), ()>> {
    let length = match bytes[0] {
        0x00..=0x7f => 1,
        0xc2..=0xdf => 2,
        0xe0..=0xef => 3,
        0xf0..=0xf4 => 4,
        _ => return Some(Err(())),
    };
    if bytes.len() < length {
        // A truncated scalar is incomplete only while its bytes are valid
        // continuation bytes.
        return if bytes[1..].iter().all(|byte| byte & 0xc0 == 0x80) {
            None
        } else {
            Some(Err(()))
        };
    }
    match std::str::from_utf8(&bytes[..length]) {
        Ok(text) => text.chars().next().map(|value| Ok((value, length))),
        Err(_) => Some(Err(())),
    }
}

/// One printable scalar, reported as a key press the way Crossterm reports
/// it, with Shift for an uppercase letter.
fn text_run(bytes: &[u8]) -> Step {
    match first_char(bytes) {
        Some(Ok((value, size))) => {
            let modifiers = if value.is_uppercase() {
                KeyModifiers::SHIFT
            } else {
                KeyModifiers::NONE
            };
            Step::Consumed(
                size,
                Some(key(KeyCode::Char(value), modifiers, KeyEventKind::Press)),
            )
        }
        Some(Err(())) => Step::Consumed(1, None),
        None => Step::Incomplete,
    }
}

/// A C0 control byte as Crossterm maps it in raw mode.
fn control(byte: u8, modifiers: KeyModifiers) -> InteractionInput {
    let (code, extra) = match byte {
        b'\r' => (KeyCode::Enter, KeyModifiers::NONE),
        b'\t' => (KeyCode::Tab, KeyModifiers::NONE),
        0x7f => (KeyCode::Backspace, KeyModifiers::NONE),
        0x00 => (KeyCode::Char(' '), KeyModifiers::CONTROL),
        0x01..=0x1a => (
            KeyCode::Char(char::from(byte - 0x01 + b'a')),
            KeyModifiers::CONTROL,
        ),
        0x1c..=0x1f => (
            KeyCode::Char(char::from(byte - 0x1c + b'4')),
            KeyModifiers::CONTROL,
        ),
        _ => (KeyCode::Esc, KeyModifiers::NONE),
    };
    key(code, modifiers | extra, KeyEventKind::Press)
}

fn ss3(last: u8) -> Option<InteractionInput> {
    let code = match last {
        b'A' => KeyCode::Up,
        b'B' => KeyCode::Down,
        b'C' => KeyCode::Right,
        b'D' => KeyCode::Left,
        b'H' => KeyCode::Home,
        b'F' => KeyCode::End,
        b'P' => KeyCode::F(1),
        b'Q' => KeyCode::F(2),
        b'R' => KeyCode::F(3),
        b'S' => KeyCode::F(4),
        _ => return None,
    };
    Some(key(code, KeyModifiers::NONE, KeyEventKind::Press))
}

fn key(code: KeyCode, modifiers: KeyModifiers, kind: KeyEventKind) -> InteractionInput {
    crate::terminal::normalize(Event::Key(KeyEvent::new_with_kind(code, modifiers, kind)))
}

/// Kitty `modifiers[:event]`: the modifier value is one plus a bit set.
fn modifiers_and_kind(field: Option<&str>) -> Option<(KeyModifiers, KeyEventKind)> {
    let Some(field) = field.filter(|field| !field.is_empty()) else {
        return Some((KeyModifiers::NONE, KeyEventKind::Press));
    };
    let mut parts = field.split(':');
    let mask = parts.next()?.parse::<u16>().ok()?.saturating_sub(1);
    let kind = match parts.next() {
        None | Some("" | "1") => KeyEventKind::Press,
        Some("2") => KeyEventKind::Repeat,
        Some("3") => KeyEventKind::Release,
        Some(_) => return None,
    };
    let mut modifiers = KeyModifiers::NONE;
    for (bit, flag) in [
        (1, KeyModifiers::SHIFT),
        (2, KeyModifiers::ALT),
        (4, KeyModifiers::CONTROL),
        (8, KeyModifiers::SUPER),
        (16, KeyModifiers::HYPER),
        (32, KeyModifiers::META),
    ] {
        if mask & bit != 0 {
            modifiers |= flag;
        }
    }
    Some((modifiers, kind))
}

fn csi_input(parameters: &str, last: u8) -> Option<InteractionInput> {
    if let Some(mouse) = parameters.strip_prefix('<') {
        return sgr_mouse(mouse, last);
    }
    // Private replies (`?…u` keyboard flags, `?…c` device attributes) and
    // cursor position reports are answers to queries, not input.
    if parameters.starts_with(['?', '>', '=']) {
        return None;
    }
    let mut fields = parameters.split(';');
    match last {
        b'u' => kitty_key(parameters),
        b'~' => {
            let number = fields.next()?.parse::<u16>().ok()?;
            let code = match number {
                1 | 7 => KeyCode::Home,
                2 => KeyCode::Insert,
                3 => KeyCode::Delete,
                4 | 8 => KeyCode::End,
                5 => KeyCode::PageUp,
                6 => KeyCode::PageDown,
                11..=15 => KeyCode::F((number - 10) as u8),
                17..=21 => KeyCode::F((number - 11) as u8),
                23..=26 => KeyCode::F((number - 12) as u8),
                28 | 29 => KeyCode::F((number - 13) as u8),
                31..=34 => KeyCode::F((number - 14) as u8),
                // 200 opens a bracketed paste and 201 closes an empty one.
                _ => return None,
            };
            let (modifiers, kind) = modifiers_and_kind(fields.next())?;
            Some(key(code, modifiers, kind))
        }
        b'I' if parameters.is_empty() => Some(InteractionInput::TerminalFocus { focused: true }),
        b'O' if parameters.is_empty() => Some(InteractionInput::TerminalFocus { focused: false }),
        b'Z' => Some(key(
            KeyCode::BackTab,
            KeyModifiers::SHIFT,
            KeyEventKind::Press,
        )),
        b'R' if !parameters.is_empty() => None,
        b'A' | b'B' | b'C' | b'D' | b'E' | b'H' | b'F' | b'P' | b'Q' | b'R' | b'S' => {
            let code = match last {
                b'A' => KeyCode::Up,
                b'B' => KeyCode::Down,
                b'C' => KeyCode::Right,
                b'D' => KeyCode::Left,
                b'E' => KeyCode::KeypadBegin,
                b'H' => KeyCode::Home,
                b'F' => KeyCode::End,
                b'P' => KeyCode::F(1),
                b'Q' => KeyCode::F(2),
                b'R' => KeyCode::F(3),
                _ => KeyCode::F(4),
            };
            // `CSI 1 ; modifiers[:event] A`; the leading 1 carries nothing.
            let _ = fields.next();
            let (modifiers, kind) = modifiers_and_kind(fields.next())?;
            Some(key(code, modifiers, kind))
        }
        _ => None,
    }
}

/// `CSI code[:shifted[:base]] ; modifiers[:event] ; text u`.
fn kitty_key(parameters: &str) -> Option<InteractionInput> {
    let mut fields = parameters.split(';');
    let code = fields.next()?.split(':').next()?.parse::<u32>().ok()?;
    let (mut modifiers, kind) = modifiers_and_kind(fields.next())?;
    let text: Option<String> = fields
        .next()
        .filter(|field| !field.is_empty())
        .and_then(|field| {
            field
                .split(':')
                .map(|value| value.parse::<u32>().ok().and_then(char::from_u32))
                .collect()
        })
        .filter(|text: &String| !text.is_empty() && !text.chars().any(char::is_control));
    if kind != KeyEventKind::Release
        && let Some(text) = text
    {
        // The associated text is what the key types with the active layout.
        let mut chars = text.chars();
        return Some(match (chars.next(), chars.next()) {
            (Some(value), None) => key(KeyCode::Char(value), modifiers, kind),
            _ => InteractionInput::Text { text },
        });
    }
    let code = match code {
        27 => KeyCode::Esc,
        13 => KeyCode::Enter,
        9 if modifiers.contains(KeyModifiers::SHIFT) => KeyCode::BackTab,
        9 => KeyCode::Tab,
        127 | 8 => KeyCode::Backspace,
        _ => functional(code).or_else(|| char::from_u32(code).map(KeyCode::Char))?,
    };
    if let KeyCode::Modifier(modifier) = code {
        modifiers |= match modifier {
            ModifierKeyCode::LeftShift | ModifierKeyCode::RightShift => KeyModifiers::SHIFT,
            ModifierKeyCode::LeftControl | ModifierKeyCode::RightControl => KeyModifiers::CONTROL,
            ModifierKeyCode::LeftAlt | ModifierKeyCode::RightAlt => KeyModifiers::ALT,
            ModifierKeyCode::LeftSuper | ModifierKeyCode::RightSuper => KeyModifiers::SUPER,
            ModifierKeyCode::LeftHyper | ModifierKeyCode::RightHyper => KeyModifiers::HYPER,
            ModifierKeyCode::LeftMeta | ModifierKeyCode::RightMeta => KeyModifiers::META,
            _ => KeyModifiers::NONE,
        };
    }
    Some(key(code, modifiers, kind))
}

/// Kitty's private-use functional key codes, mapped as Crossterm maps them.
fn functional(code: u32) -> Option<KeyCode> {
    const KEYPAD: [char; 17] = [
        '0', '1', '2', '3', '4', '5', '6', '7', '8', '9', '.', '/', '*', '-', '+', '\r', '=',
    ];
    const MEDIA: [MediaKeyCode; 13] = [
        MediaKeyCode::Play,
        MediaKeyCode::Pause,
        MediaKeyCode::PlayPause,
        MediaKeyCode::Reverse,
        MediaKeyCode::Stop,
        MediaKeyCode::FastForward,
        MediaKeyCode::Rewind,
        MediaKeyCode::TrackNext,
        MediaKeyCode::TrackPrevious,
        MediaKeyCode::Record,
        MediaKeyCode::LowerVolume,
        MediaKeyCode::RaiseVolume,
        MediaKeyCode::MuteVolume,
    ];
    const MODIFIERS: [ModifierKeyCode; 14] = [
        ModifierKeyCode::LeftShift,
        ModifierKeyCode::LeftControl,
        ModifierKeyCode::LeftAlt,
        ModifierKeyCode::LeftSuper,
        ModifierKeyCode::LeftHyper,
        ModifierKeyCode::LeftMeta,
        ModifierKeyCode::RightShift,
        ModifierKeyCode::RightControl,
        ModifierKeyCode::RightAlt,
        ModifierKeyCode::RightSuper,
        ModifierKeyCode::RightHyper,
        ModifierKeyCode::RightMeta,
        ModifierKeyCode::IsoLevel3Shift,
        ModifierKeyCode::IsoLevel5Shift,
    ];
    let index = |first: u32| (code - first) as usize;
    Some(match code {
        57358 => KeyCode::CapsLock,
        57359 => KeyCode::ScrollLock,
        57360 => KeyCode::NumLock,
        57361 => KeyCode::PrintScreen,
        57362 => KeyCode::Pause,
        57363 => KeyCode::Menu,
        57376..=57398 => KeyCode::F((code - 57376 + 13) as u8),
        57399..=57415 if KEYPAD[index(57399)] == '\r' => KeyCode::Enter,
        57399..=57415 => KeyCode::Char(KEYPAD[index(57399)]),
        57416 => KeyCode::Char(','),
        57417 => KeyCode::Left,
        57418 => KeyCode::Right,
        57419 => KeyCode::Up,
        57420 => KeyCode::Down,
        57421 => KeyCode::PageUp,
        57422 => KeyCode::PageDown,
        57423 => KeyCode::Home,
        57424 => KeyCode::End,
        57425 => KeyCode::Insert,
        57426 => KeyCode::Delete,
        57427 => KeyCode::KeypadBegin,
        57428..=57440 => KeyCode::Media(MEDIA[index(57428)]),
        57441..=57454 => KeyCode::Modifier(MODIFIERS[index(57441)]),
        _ => return None,
    })
}

/// `CSI < button ; column ; row (M|m)` with one-based cells.
fn sgr_mouse(parameters: &str, last: u8) -> Option<InteractionInput> {
    let mut fields = parameters.split(';');
    let mut next = || fields.next()?.parse::<u16>().ok();
    let (code, column, row) = (next()?, next()?, next()?);
    let mut modifiers = KeyModifiers::NONE;
    for (bit, flag) in [
        (4, KeyModifiers::SHIFT),
        (8, KeyModifiers::ALT),
        (16, KeyModifiers::CONTROL),
    ] {
        if code & bit != 0 {
            modifiers |= flag;
        }
    }
    let button = (code & 0b11) | ((code & 0b1100_0000) >> 4);
    let dragging = code & 0b10_0000 != 0;
    let kind = match (button, dragging) {
        (0, false) => MouseEventKind::Down(MouseButton::Left),
        (1, false) => MouseEventKind::Down(MouseButton::Middle),
        (2, false) => MouseEventKind::Down(MouseButton::Right),
        (0, true) => MouseEventKind::Drag(MouseButton::Left),
        (1, true) => MouseEventKind::Drag(MouseButton::Middle),
        (2, true) => MouseEventKind::Drag(MouseButton::Right),
        (3, false) => MouseEventKind::Up(MouseButton::Left),
        (3..=5, true) => MouseEventKind::Moved,
        (4, false) => MouseEventKind::ScrollUp,
        (5, false) => MouseEventKind::ScrollDown,
        (6, false) => MouseEventKind::ScrollLeft,
        (7, false) => MouseEventKind::ScrollRight,
        _ => return None,
    };
    let kind = match (kind, last) {
        (MouseEventKind::Down(button), b'm') => MouseEventKind::Up(button),
        (kind, _) => kind,
    };
    Some(crate::terminal::normalize(Event::Mouse(MouseEvent {
        kind,
        column: column.saturating_sub(1),
        row: row.saturating_sub(1),
        modifiers,
    })))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{KeyPhase, KeySymbol, Modifiers, PointerButton, PointerKind};

    fn decode(chunks: &[&[u8]]) -> Vec<InteractionInput> {
        let mut decoder = Decoder::default();
        let mut out = VecDeque::new();
        for chunk in chunks {
            decoder.feed(chunk, &mut out);
        }
        decoder.flush_escape(&mut out);
        out.into()
    }

    fn press(key: KeySymbol, modifiers: Modifiers) -> InteractionInput {
        InteractionInput::Key {
            key,
            phase: KeyPhase::Press,
            modifiers,
        }
    }

    fn shift() -> Modifiers {
        Modifiers {
            shift: true,
            ..Modifiers::default()
        }
    }

    #[test]
    fn associated_text_replaces_the_base_layout_key() {
        // Kitty with flags 1|2|8|16, recorded for Shift+a, AltGr+q on a German
        // layout, a dead acute followed by e, and the release of e.
        let inputs = decode(&[b"\x1b[97;2;65u\x1b[113;1;64u\x1b[101;1;233u\x1b[101;1:3u"]);
        assert_eq!(
            inputs,
            [
                press(KeySymbol::Character('A'), shift()),
                press(KeySymbol::Character('@'), Modifiers::default()),
                press(KeySymbol::Character('é'), Modifiers::default()),
                InteractionInput::Key {
                    key: KeySymbol::Character('e'),
                    phase: KeyPhase::Release,
                    modifiers: Modifiers::default(),
                },
            ]
        );
        // Without the text field the base code is reported, as before.
        assert_eq!(
            decode(&[b"\x1b[97;2u"]),
            [press(KeySymbol::Character('a'), shift())]
        );
    }

    #[test]
    fn multi_scalar_associated_text_becomes_text() {
        // An emoji with a skin tone typed by one key, then an input-method
        // commit sent as plain UTF-8 between two key reports: one key press
        // per scalar, as Crossterm reports plain text.
        let inputs = decode(&[
            b"\x1b[128075;1;128075:127997u",
            "漢字".as_bytes(),
            b"\x1b[13u",
            b"Q",
        ]);
        assert_eq!(
            inputs,
            [
                InteractionInput::Text {
                    text: "\u{1f44b}\u{1f3fd}".into()
                },
                press(KeySymbol::Character('漢'), Modifiers::default()),
                press(KeySymbol::Character('字'), Modifiers::default()),
                press(KeySymbol::Enter, Modifiers::default()),
                press(KeySymbol::Character('Q'), shift()),
            ]
        );
    }

    #[test]
    fn reports_split_across_reads_wait_for_their_end() {
        let commit = "かな".as_bytes();
        let inputs = decode(&[
            b"\x1b",
            b"[97;",
            b"1;9",
            b"7u",
            &commit[..2],
            &commit[2..],
            b"\x1b[200~a\x1b",
            b"[201~",
        ]);
        assert_eq!(
            inputs,
            [
                press(KeySymbol::Character('a'), Modifiers::default()),
                press(KeySymbol::Character('か'), Modifiers::default()),
                press(KeySymbol::Character('な'), Modifiers::default()),
                InteractionInput::Paste { text: "a".into() },
            ]
        );
    }

    #[test]
    fn session_reports_decode_as_crossterm_decodes_them() {
        let inputs = decode(&[
            b"\x1b[120;1:1u\x1b[120;1:2u",
            b"\x1b[103;5:1u",
            b"\x1b[<32;2;1M\x1b[<67;2;1M\x1b[<64;2;1M\x1b[<0;3;4m",
            "\x1b[200~alpha\nβ\x1b[201~".as_bytes(),
            b"\x1b[O\x1b[I",
            b"\x1b[27;1:1u\x1b[9;2u\x1b[1;5A\x1b[3~\x1b[15;2:3~\x1bOP",
            b"\x1b[?27u\x1b[?1;2c\x1b[3;1R",
            b"\x1b[57441;2u\x1b[57399u",
            b"\r\x7f\x01",
        ]);
        let control = Modifiers {
            control: true,
            ..Modifiers::default()
        };
        let pointer = |pointer, column, row| InteractionInput::Pointer {
            column,
            row,
            pointer,
            modifiers: Modifiers::default(),
        };
        assert_eq!(
            inputs,
            [
                press(KeySymbol::Character('x'), Modifiers::default()),
                InteractionInput::Key {
                    key: KeySymbol::Character('x'),
                    phase: KeyPhase::Repeat,
                    modifiers: Modifiers::default(),
                },
                press(KeySymbol::Character('g'), control),
                pointer(PointerKind::Drag(PointerButton::Left), 1, 0),
                pointer(PointerKind::Wheel { x: 1, y: 0 }, 1, 0),
                pointer(PointerKind::Wheel { x: 0, y: -1 }, 1, 0),
                pointer(PointerKind::Up(PointerButton::Left), 2, 3),
                InteractionInput::Paste {
                    text: "alpha\nβ".into()
                },
                InteractionInput::TerminalFocus { focused: false },
                InteractionInput::TerminalFocus { focused: true },
                press(KeySymbol::Escape, Modifiers::default()),
                press(KeySymbol::Tab, shift()),
                press(KeySymbol::Up, control),
                press(KeySymbol::Delete, Modifiers::default()),
                InteractionInput::Key {
                    key: KeySymbol::Function(5),
                    phase: KeyPhase::Release,
                    modifiers: shift(),
                },
                press(KeySymbol::Function(1), Modifiers::default()),
                press(KeySymbol::Modifier("LeftShift".into()), shift()),
                press(KeySymbol::Character('0'), Modifiers::default()),
                press(KeySymbol::Enter, Modifiers::default()),
                press(KeySymbol::Backspace, Modifiers::default()),
                press(KeySymbol::Character('a'), control),
            ]
        );
    }

    #[test]
    fn decoded_terminal_text_reaches_a_field_as_whole_clusters() {
        let mut field = crate::Editor::new(crate::EditMode::Field, "");
        // A terminal input-method commit of a ZWJ family, sent as UTF-8,
        // then a Kitty key with base `e` and associated text `é`.
        let bytes = ["👨‍👩‍👧".as_bytes(), b"\x1b[101;1;233u"].concat();
        for input in decode(&[&bytes]) {
            field.handle_input(&input);
        }
        assert_eq!(field.value(), "👨‍👩‍👧é");
        assert_eq!(field.cursor(), field.value().len());
        // Backspace removes the accented letter, then the whole family.
        let backspace = press(KeySymbol::Backspace, Modifiers::default());
        field.handle_input(&backspace);
        assert_eq!(field.value(), "👨‍👩‍👧");
        field.handle_input(&backspace);
        assert_eq!(field.value(), "");
    }

    #[test]
    fn a_lone_escape_waits_for_a_following_byte() {
        let mut decoder = Decoder::default();
        let mut out = VecDeque::new();
        decoder.feed(b"\x1b", &mut out);
        assert!(out.is_empty() && decoder.pending_escape());
        decoder.flush_escape(&mut out);
        assert_eq!(
            Vec::from(std::mem::take(&mut out)),
            [press(KeySymbol::Escape, Modifiers::default())]
        );
        // Escape then a letter is Alt plus the letter.
        decoder.feed(b"\x1bx", &mut out);
        assert_eq!(
            Vec::from(out),
            [press(
                KeySymbol::Character('x'),
                Modifiers {
                    alt: true,
                    ..Modifiers::default()
                }
            )]
        );
    }

    #[test]
    fn malformed_bytes_are_dropped_without_stalling() {
        let inputs = decode(&[b"\xff\x1b[1;\x07", b"\x1b[999999999999u", b"k"]);
        assert_eq!(
            inputs,
            [
                press(
                    KeySymbol::Character('g'),
                    Modifiers {
                        control: true,
                        ..Modifiers::default()
                    }
                ),
                press(KeySymbol::Character('k'), Modifiers::default()),
            ]
        );
    }
}
