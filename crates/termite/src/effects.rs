//! Explicit write-only transport effects: clipboard export and the terminal bell.

use serde::Serialize;

use crate::{Error, Mode, Session};

/// Why a requested transport effect was not written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EffectUnavailable {
    /// The application has not enabled clipboard export.
    Disabled,
    /// The in-memory session has no display transport.
    Headless,
    /// The live terminal is suspended and has released its modes.
    Suspended,
    /// The browser client only writes the clipboard while handling a key press or pointer button.
    Gesture,
    /// The active client does not provide the effect.
    Unsupported,
}

/// The outcome of a clipboard export or bell request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportEffect {
    /// The command was written to the active transport. The terminal or browser decides
    /// whether the write is honored, shown or heard.
    Emitted,
    /// The request could not be written; the reason says why.
    Unavailable(EffectUnavailable),
}

impl TransportEffect {
    /// Whether the request was written to the transport.
    pub const fn emitted(self) -> bool {
        matches!(self, Self::Emitted)
    }
}

/// Browser client state that lets a gesture-triggered copy reach the page.
#[derive(Debug, Default)]
pub(crate) struct BrowserEffects {
    pub(crate) gesture: bool,
    pub(crate) clipboard: Option<String>,
}

impl Session {
    /// Opt into exporting copies to the host clipboard over OSC 52 or the browser client.
    /// The session clipboard is updated either way.
    pub fn set_clipboard_export(&mut self, enabled: bool) -> Result<(), Error> {
        self.ensure_open()?;
        self.clipboard_export = enabled;
        Ok(())
    }

    /// Whether copies are exported to the host clipboard.
    pub fn clipboard_export(&self) -> Result<bool, Error> {
        self.ensure_open()?;
        Ok(self.clipboard_export)
    }

    /// Replace the session clipboard and export it when enabled on a capable transport.
    /// An empty text clears the copied content and exports an empty payload.
    pub fn copy_to_clipboard(&mut self, text: impl Into<String>) -> Result<TransportEffect, Error> {
        self.ensure_open()?;
        let text = text.into();
        let effect = if !self.clipboard_export {
            TransportEffect::Unavailable(EffectUnavailable::Disabled)
        } else if let Some(browser) = &mut self.browser_effects {
            if browser.gesture {
                browser.clipboard = Some(text.clone());
                TransportEffect::Emitted
            } else {
                TransportEffect::Unavailable(EffectUnavailable::Gesture)
            }
        } else {
            let mut command = Vec::with_capacity(8 + text.len().div_ceil(3) * 4);
            command.extend_from_slice(b"\x1b]52;c;");
            encode_base64(text.as_bytes(), &mut command);
            command.extend_from_slice(b"\x1b\\");
            self.write_effect(&command)?
        };
        self.clipboard = Some(text);
        Ok(effect)
    }

    /// Ask the live terminal to ring its bell. The emulator settings decide the result.
    pub fn bell(&mut self) -> Result<TransportEffect, Error> {
        self.ensure_open()?;
        if self.browser_effects.is_some() {
            return Ok(TransportEffect::Unavailable(EffectUnavailable::Unsupported));
        }
        self.write_effect(b"\x07")
    }

    fn write_effect(&mut self, command: &[u8]) -> Result<TransportEffect, Error> {
        let reason = match &mut self.mode {
            Mode::Live(terminal) => match terminal.write_effect(command) {
                Ok(()) => return Ok(TransportEffect::Emitted),
                Err(error) => {
                    let _ = self.close();
                    return Err(error.into());
                }
            },
            Mode::Suspended(_) => EffectUnavailable::Suspended,
            Mode::Headless => EffectUnavailable::Headless,
            Mode::Closed => return Err(Error::Closed),
        };
        Ok(TransportEffect::Unavailable(reason))
    }

    pub(crate) fn clipboard_export_available(&self) -> bool {
        self.clipboard_export
            && (self.browser_effects.is_some() || matches!(&self.mode, Mode::Live(_)))
    }

    pub(crate) fn bell_available(&self) -> bool {
        self.browser_effects.is_none() && matches!(&self.mode, Mode::Live(_))
    }
}

fn encode_base64(input: &[u8], output: &mut Vec<u8>) {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    for chunk in input.chunks(3) {
        let bits = (u32::from(chunk[0]) << 16)
            | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8)
            | u32::from(*chunk.get(2).unwrap_or(&0));
        for index in 0..4 {
            if index <= chunk.len() {
                output.push(ALPHABET[(bits >> (18 - 6 * index)) as usize & 63]);
            } else {
                output.push(b'=');
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::encode_base64;

    #[test]
    fn base64_matches_rfc_4648_vectors() {
        for (input, expected) in [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg=="),
            ("fooba", "Zm9vYmE="),
            ("foobar", "Zm9vYmFy"),
        ] {
            let mut output = Vec::new();
            encode_base64(input.as_bytes(), &mut output);
            assert_eq!(output, expected.as_bytes());
        }
    }
}
