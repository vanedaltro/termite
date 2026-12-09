//! Decode terminal input bytes into the events Termite routes.
//!
//! Native sessions read input through Crossterm, whose byte parser is not
//! public. This decoder covers the same sequence families, so the
//! `input_decode` target can turn arbitrary bytes into the decoded events
//! a terminal can deliver: legacy keys and control bytes, Alt prefixes,
//! CSI and SS3 cursor and function keys with modifiers, the Kitty keyboard
//! protocol (`CSI codepoint ; modifiers : event u`), SGR mouse
//! (`CSI < b ; x ; y M|m`), X10 mouse (`CSI M b x y`), bracketed paste,
//! focus reports and window-size reports.
//!
//! Every event it returns is one Crossterm can produce, so whatever Termite
//! does wrong with it is a library bug, not a harness artifact.

use termite::{InteractionInput, KeyPhase, KeySymbol, Modifiers, PointerButton, PointerKind};

/// Decode `bytes` into events. Malformed sequences are skipped, as a
/// terminal parser would.
pub fn decode(bytes: &[u8]) -> Vec<InteractionInput> {
    let mut events = Vec::new();
    let mut rest = bytes;
    while !rest.is_empty() {
        let (event, used) = next(rest);
        rest = &rest[used.max(1).min(rest.len())..];
        events.extend(event);
    }
    events
}

fn key(key: KeySymbol, modifiers: Modifiers) -> InteractionInput {
    InteractionInput::Key {
        key,
        phase: KeyPhase::Press,
        modifiers,
    }
}

fn plain(symbol: KeySymbol) -> Option<InteractionInput> {
    Some(key(symbol, Modifiers::default()))
}

fn next(bytes: &[u8]) -> (Option<InteractionInput>, usize) {
    match bytes[0] {
        0x1b => escape(bytes),
        b'\r' | b'\n' => (plain(KeySymbol::Enter), 1),
        b'\t' => (plain(KeySymbol::Tab), 1),
        0x7f | 0x08 => (plain(KeySymbol::Backspace), 1),
        0 => (plain(KeySymbol::Null), 1),
        control @ 0x01..=0x1a => (
            Some(key(
                KeySymbol::Character(char::from(control - 1 + b'a')),
                Modifiers {
                    control: true,
                    ..Modifiers::default()
                },
            )),
            1,
        ),
        0x1c..=0x1f => (None, 1),
        _ => {
            let (character, used) = utf8(bytes);
            (
                character.map(|c| key(KeySymbol::Character(c), Modifiers::default())),
                used,
            )
        }
    }
}

fn utf8(bytes: &[u8]) -> (Option<char>, usize) {
    let width = match bytes[0] {
        0x00..=0x7f => 1,
        0xc0..=0xdf => 2,
        0xe0..=0xef => 3,
        0xf0..=0xf7 => 4,
        _ => return (None, 1),
    };
    match bytes
        .get(..width)
        .and_then(|slice| std::str::from_utf8(slice).ok())
    {
        Some(text) => (text.chars().next(), width),
        None => (None, 1),
    }
}

fn escape(bytes: &[u8]) -> (Option<InteractionInput>, usize) {
    match bytes.get(1) {
        None => (plain(KeySymbol::Escape), 1),
        Some(b'[') => csi(bytes),
        Some(b'O') => match bytes.get(2) {
            Some(&final_byte) => (cursor_or_function(final_byte, Modifiers::default()), 3),
            None => (None, 2),
        },
        Some(0x1b) => (plain(KeySymbol::Escape), 1),
        Some(_) => {
            // Alt plus the next key.
            let (event, used) = next(&bytes[1..]);
            let event = event.map(|event| match event {
                InteractionInput::Key {
                    key,
                    phase,
                    mut modifiers,
                } => {
                    modifiers.alt = true;
                    InteractionInput::Key {
                        key,
                        phase,
                        modifiers,
                    }
                }
                other => other,
            });
            (event, used + 1)
        }
    }
}

/// Decode `CSI`: parameters, then one final byte.
fn csi(bytes: &[u8]) -> (Option<InteractionInput>, usize) {
    if bytes.get(2) == Some(&b'M') {
        return x10_mouse(bytes);
    }
    let start = 2;
    let Some(end) = bytes[start..]
        .iter()
        .position(|byte| (0x40..=0x7e).contains(byte))
        .map(|offset| start + offset)
    else {
        return (None, bytes.len());
    };
    let parameters = &bytes[start..end];
    let final_byte = bytes[end];
    let used = end + 1;
    if parameters == b"200" && final_byte == b'~' {
        return paste(bytes, used);
    }
    if let Some(sgr) = parameters.strip_prefix(b"<") {
        return (sgr_mouse(sgr, final_byte), used);
    }
    let Ok(text) = std::str::from_utf8(parameters) else {
        return (None, used);
    };
    let fields: Vec<&str> = text.split(';').collect();
    let number = |index: usize| -> Option<u32> {
        fields
            .get(index)
            .and_then(|field| field.split(':').next())
            .and_then(|field| field.parse().ok())
    };
    let modifier_field = fields.get(1).copied().unwrap_or("");
    let mut modifier_parts = modifier_field.split(':');
    let modifiers = modifiers(
        modifier_parts
            .next()
            .and_then(|m| m.parse().ok())
            .unwrap_or(1),
    );
    let phase = match modifier_parts.next().and_then(|e| e.parse::<u8>().ok()) {
        Some(2) => KeyPhase::Repeat,
        Some(3) => KeyPhase::Release,
        _ => KeyPhase::Press,
    };
    let event = match final_byte {
        b'u' => number(0)
            .and_then(kitty_key)
            .map(|symbol| InteractionInput::Key {
                key: symbol,
                phase,
                modifiers,
            }),
        b'~' => number(0)
            .and_then(tilde_key)
            .map(|symbol| InteractionInput::Key {
                key: symbol,
                phase,
                modifiers,
            }),
        b'I' if parameters.is_empty() => Some(InteractionInput::TerminalFocus { focused: true }),
        b'O' if parameters.is_empty() => Some(InteractionInput::TerminalFocus { focused: false }),
        b'Z' => Some(key(
            KeySymbol::Tab,
            Modifiers {
                shift: true,
                ..Modifiers::default()
            },
        )),
        b't' if number(0) == Some(8) => Some(InteractionInput::Resize {
            rows: clamp16(number(1)),
            columns: clamp16(number(2)),
        }),
        other => cursor_or_function(other, modifiers).map(|event| match event {
            InteractionInput::Key { key, modifiers, .. } => InteractionInput::Key {
                key,
                phase,
                modifiers,
            },
            other => other,
        }),
    };
    (event, used)
}

fn clamp16(value: Option<u32>) -> u16 {
    value.map_or(0, |value| u16::try_from(value).unwrap_or(u16::MAX))
}

fn cursor_or_function(final_byte: u8, modifiers: Modifiers) -> Option<InteractionInput> {
    let symbol = match final_byte {
        b'A' => KeySymbol::Up,
        b'B' => KeySymbol::Down,
        b'C' => KeySymbol::Right,
        b'D' => KeySymbol::Left,
        b'H' => KeySymbol::Home,
        b'F' => KeySymbol::End,
        b'E' => KeySymbol::KeypadBegin,
        b'P' => KeySymbol::Function(1),
        b'Q' => KeySymbol::Function(2),
        b'R' => KeySymbol::Function(3),
        b'S' => KeySymbol::Function(4),
        _ => return None,
    };
    Some(key(symbol, modifiers))
}

/// xterm modifier parameters are one more than a bit set.
fn modifiers(parameter: u32) -> Modifiers {
    let bits = parameter.saturating_sub(1);
    Modifiers {
        shift: bits & 1 != 0,
        alt: bits & 2 != 0,
        control: bits & 4 != 0,
        super_key: bits & 8 != 0,
        hyper: bits & 16 != 0,
        meta: bits & 32 != 0,
    }
}

fn tilde_key(code: u32) -> Option<KeySymbol> {
    Some(match code {
        1 | 7 => KeySymbol::Home,
        2 => KeySymbol::Insert,
        3 => KeySymbol::Delete,
        4 | 8 => KeySymbol::End,
        5 => KeySymbol::PageUp,
        6 => KeySymbol::PageDown,
        11..=15 => KeySymbol::Function((code - 10) as u8),
        17..=21 => KeySymbol::Function((code - 11) as u8),
        23..=26 => KeySymbol::Function((code - 12) as u8),
        28 | 29 => KeySymbol::Function((code - 15) as u8),
        31..=34 => KeySymbol::Function((code - 14) as u8),
        _ => return None,
    })
}

/// The Kitty keyboard protocol's code points, including its private-use
/// functional keys.
fn kitty_key(code: u32) -> Option<KeySymbol> {
    Some(match code {
        9 => KeySymbol::Tab,
        13 => KeySymbol::Enter,
        27 => KeySymbol::Escape,
        127 => KeySymbol::Backspace,
        57358 => KeySymbol::CapsLock,
        57359 => KeySymbol::ScrollLock,
        57360 => KeySymbol::NumLock,
        57361 => KeySymbol::PrintScreen,
        57362 => KeySymbol::Pause,
        57363 => KeySymbol::Menu,
        57364..=57398 => KeySymbol::Function((code - 57364 + 1) as u8),
        57399..=57427 => KeySymbol::Character(char::from_digit((code - 57399) % 10, 10)?),
        57428..=57440 => KeySymbol::Media(format!("Media{}", code - 57428)),
        57441..=57452 => KeySymbol::Modifier(format!("Modifier{}", code - 57441)),
        code => KeySymbol::Character(char::from_u32(code)?),
    })
}

/// `CSI < button ; column ; row M|m`, one-based coordinates.
fn sgr_mouse(parameters: &[u8], final_byte: u8) -> Option<InteractionInput> {
    let text = std::str::from_utf8(parameters).ok()?;
    let mut fields = text.split(';').map(|field| field.parse::<u32>().ok());
    let (button, column, row) = (fields.next()??, fields.next()??, fields.next()??);
    if !matches!(final_byte, b'M' | b'm') {
        return None;
    }
    let column = u16::try_from(column.saturating_sub(1)).unwrap_or(u16::MAX);
    let row = u16::try_from(row.saturating_sub(1)).unwrap_or(u16::MAX);
    mouse(button, column, row, final_byte == b'm')
}

/// `CSI M` followed by three bytes, each offset by 32.
fn x10_mouse(bytes: &[u8]) -> (Option<InteractionInput>, usize) {
    let Some(&[button, column, row]) = bytes
        .get(3..6)
        .map(|slice| <&[u8; 3]>::try_from(slice).unwrap())
    else {
        return (None, bytes.len());
    };
    let button = u32::from(button.saturating_sub(32));
    let event = mouse(
        button,
        u16::from(column.saturating_sub(33)),
        u16::from(row.saturating_sub(33)),
        button & 3 == 3,
    );
    (event, 6)
}

fn mouse(button: u32, column: u16, row: u16, release: bool) -> Option<InteractionInput> {
    let modifiers = Modifiers {
        shift: button & 4 != 0,
        alt: button & 8 != 0,
        control: button & 16 != 0,
        ..Modifiers::default()
    };
    let pressed = match button & 3 {
        0 => PointerButton::Left,
        1 => PointerButton::Middle,
        2 => PointerButton::Right,
        _ => PointerButton::Left,
    };
    let pointer = if button & 64 != 0 {
        match button & 3 {
            0 => PointerKind::Wheel { x: 0, y: -1 },
            1 => PointerKind::Wheel { x: 0, y: 1 },
            2 => PointerKind::Wheel { x: -1, y: 0 },
            _ => PointerKind::Wheel { x: 1, y: 0 },
        }
    } else if button & 32 != 0 {
        if button & 3 == 3 {
            PointerKind::Move
        } else {
            PointerKind::Drag(pressed)
        }
    } else if release {
        PointerKind::Up(pressed)
    } else {
        PointerKind::Down(pressed)
    };
    Some(InteractionInput::Pointer {
        column,
        row,
        pointer,
        modifiers,
    })
}

/// Bracketed paste: text up to `CSI 201 ~`, or to the end of the input.
fn paste(bytes: &[u8], start: usize) -> (Option<InteractionInput>, usize) {
    const END: &[u8] = b"\x1b[201~";
    let body = &bytes[start..];
    let (text, used) = match body.windows(END.len()).position(|window| window == END) {
        Some(end) => (&body[..end], start + end + END.len()),
        None => (body, bytes.len()),
    };
    let text = String::from_utf8_lossy(text).into_owned();
    (Some(InteractionInput::Paste { text }), used)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_the_sequence_families() {
        let events = decode(
            b"a\x1b[<0;3;2M\x1b[<0;3;2m\x1b[200~hi\x1b[201~\x1b[97;5u\x1b[1;2A\x1b[15~\x1b[M #!",
        );
        assert_eq!(events.len(), 8, "{events:?}");
        assert!(matches!(
            events[1],
            InteractionInput::Pointer {
                column: 2,
                row: 1,
                ..
            }
        ));
        assert_eq!(events[3], InteractionInput::Paste { text: "hi".into() });
        assert!(
            matches!(&events[4], InteractionInput::Key { key: KeySymbol::Character('a'), modifiers, .. } if modifiers.control)
        );
        assert!(matches!(
            &events[6],
            InteractionInput::Key {
                key: KeySymbol::Function(5),
                ..
            }
        ));
    }
}
