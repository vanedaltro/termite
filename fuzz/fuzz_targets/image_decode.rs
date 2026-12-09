//! PNG and JPEG decoding, cell fallbacks and terminal image encoders.
//!
//! The input is the image file. Two trailing bytes pick the cell area, fit,
//! alignment and fallback; a decoded image is drawn with them and encoded
//! for the Kitty, iTerm2 and Sixel protocols. The same bytes also go
//! through the base64 path the scene protocol uses.
#![no_main]

use libfuzzer_sys::fuzz_target;
use serde_json::json;
use termite::{
    Image, ImageAlign, ImageCellMode, ImageFit, ImageView, Node, iterm2_sequence, kitty_sequence,
    sixel_sequence,
};

fuzz_target!(|data: &[u8]| {
    let shape = data.last().copied().unwrap_or(0);
    let columns = u16::from(shape & 0x1f) + 1;
    let rows = u16::from(shape >> 5) + 1;
    let fit = [
        ImageFit::Contain,
        ImageFit::Cover,
        ImageFit::Fill,
        ImageFit::None,
    ][usize::from(shape % 4)];
    let fallback = [
        ImageCellMode::HalfBlock,
        ImageCellMode::Quadrant,
        ImageCellMode::Braille,
    ][usize::from(shape % 3)];
    let align =
        [ImageAlign::Start, ImageAlign::Center, ImageAlign::End][usize::from(shape % 5 % 3)];

    if let Ok(image) = Image::decode(data) {
        let pixels = image.pixels();
        let (width, height) = (pixels.width(), pixels.height());
        // The protocol encoders run on the pixels a placement would send.
        if u64::from(width) * u64::from(height) <= 64 * 64 {
            let _ = kitty_sequence(1, width, height, pixels.pixels(), columns, rows);
            let _ = sixel_sequence(width, height, pixels.pixels());
        }
        let _ = iterm2_sequence(data, columns, rows);
        let view = ImageView::new(image)
            .with_fit(fit)
            .with_align(align, align)
            .with_fallback(fallback)
            .with_alt("fuzz");
        let mut session = termite_fuzz::headless(columns, rows);
        if session.submit(Node::image(1, view)).is_ok() {
            termite_fuzz::render(&mut session);
        }
    }

    // Scene-protocol images arrive as base64 text.
    if data.len() <= 4096 {
        let mut session = termite_fuzz::headless(columns, rows);
        let encoded = base64(data);
        termite_fuzz::execute(
            &mut session,
            json!({"op": "submit", "root": {"kind": "image", "key": 1, "data": encoded, "fallback": "braille"}}),
        );
        termite_fuzz::render(&mut session);
    }
});

fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut output = String::new();
    for chunk in bytes.chunks(3) {
        let value = (u32::from(chunk[0]) << 16)
            | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8)
            | u32::from(*chunk.get(2).unwrap_or(&0));
        for index in 0..4 {
            output.push(if index <= chunk.len() {
                char::from(ALPHABET[(value >> (18 - 6 * index)) as usize & 63])
            } else {
                '='
            });
        }
    }
    output
}
