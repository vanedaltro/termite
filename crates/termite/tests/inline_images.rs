//! Inline images: decoding, fitting, subcell fallback, protocol encoders,
//! scene protocol and exports.

use serde_json::{Value, json};
use termite::InteractionInput;
use termite::{
    Color, Error, Image, ImageAlign, ImageCellMode, ImageError, ImageFit, ImageFormat, ImageLayout,
    ImageProtocol, ImageView, Layer, Node, RgbaImage, Session, Size, Theme, document,
    iterm2_sequence, kitty_delete, kitty_sequence, sixel_sequence,
};
use termite_render::{CellBuffer, Rect, fit_rect, image_cells, resample};

const QUADRANTS: &[u8] = include_bytes!("images/quadrants.png");
const PAIR_RGB: &[u8] = include_bytes!("images/pair-rgb.png");
const GRAY: &[u8] = include_bytes!("images/gray.png");
const SOLID_JPEG: &[u8] = include_bytes!("images/solid.jpg");

const RED: [u8; 4] = [255, 0, 0, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];
const CLEAR: [u8; 4] = [0, 0, 0, 0];

fn base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut output = String::new();
    for chunk in bytes.chunks(3) {
        let value = (u32::from(chunk[0]) << 16)
            | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8)
            | u32::from(*chunk.get(2).unwrap_or(&0));
        for index in 0..4 {
            output.push(if index <= chunk.len() {
                TABLE[(value >> (18 - 6 * index)) as usize & 63] as char
            } else {
                '='
            });
        }
    }
    output
}

fn quadrants() -> Image {
    Image::decode(QUADRANTS).unwrap()
}

fn pixel(image: &RgbaImage, x: u32, y: u32) -> [u8; 4] {
    let index = ((y * image.width() + x) * 4) as usize;
    image.pixels()[index..index + 4].try_into().unwrap()
}

fn run(session: &mut Session, request: Value) -> Value {
    document::execute(session, &request.to_string()).unwrap()
}

fn symbols(frame: &termite::RenderedFrame, row: u16) -> String {
    (0..frame.size().columns)
        .map(|column| frame.cell(column, row).unwrap().symbol.clone())
        .collect()
}

#[test]
fn png_and_jpeg_decode_to_rgba() {
    let image = quadrants();
    assert_eq!((image.width(), image.height()), (4, 4));
    assert_eq!(image.format(), ImageFormat::Png);
    let pixels = image.pixels();
    assert_eq!(pixel(pixels, 0, 0), RED);
    assert_eq!(pixel(pixels, 3, 0), GREEN);
    assert_eq!(pixel(pixels, 0, 3), BLUE);
    assert_eq!(pixel(pixels, 3, 3), CLEAR);

    // RGB and grayscale PNGs gain an opaque alpha channel.
    let pair = Image::decode(PAIR_RGB).unwrap();
    assert_eq!(pixel(pair.pixels(), 0, 0), [0, 0, 0, 255]);
    assert_eq!(pixel(pair.pixels(), 1, 0), [255, 255, 255, 255]);
    let gray = Image::decode(GRAY).unwrap();
    assert_eq!(pixel(gray.pixels(), 0, 1), [192, 192, 192, 255]);

    let jpeg = Image::decode(SOLID_JPEG).unwrap();
    assert_eq!(jpeg.format(), ImageFormat::Jpeg);
    assert_eq!((jpeg.width(), jpeg.height()), (16, 8));
    let [red, green, blue, alpha] = pixel(jpeg.pixels(), 7, 3);
    assert!(red > 245 && (118..=138).contains(&green) && blue < 10 && alpha == 255);

    // Equal pixels give equal images and ids.
    assert_eq!(Image::decode(QUADRANTS).unwrap(), image);
    assert_ne!(pair, image);
}

#[test]
fn invalid_images_are_rejected() {
    assert_eq!(
        Image::decode(b"GIF89a").unwrap_err(),
        ImageError::UnsupportedFormat
    );
    assert!(matches!(
        Image::decode(&QUADRANTS[..40]).unwrap_err(),
        ImageError::Malformed(_)
    ));
    assert!(matches!(
        Image::decode(&[0xff, 0xd8, 0xff, 0x00]).unwrap_err(),
        ImageError::Malformed(_)
    ));
    assert_eq!(
        Image::decode_base64("not base64!").unwrap_err(),
        ImageError::Base64
    );
    assert_eq!(
        Image::from_rgba(20_000, 1, vec![0; 80_000]).unwrap_err(),
        ImageError::TooLarge
    );
    assert!(Image::from_rgba(2, 2, vec![0; 15]).is_err());
    assert!(Image::from_rgba(0, 2, Vec::new()).is_err());
    // An oversized PNG header is refused before its pixels are allocated.
    let mut huge = QUADRANTS.to_vec();
    huge[16..20].copy_from_slice(&40_000_u32.to_be_bytes());
    assert!(Image::decode(&huge).is_err());
}

#[test]
fn fit_modes_place_the_image_in_area_units() {
    let rect = |fit, horizontal, vertical| {
        let placed = fit_rect((4, 2), (16, 16), fit, horizontal, vertical);
        (placed.x, placed.y, placed.width, placed.height)
    };
    use ImageAlign::{Center, End, Start};
    assert_eq!(rect(ImageFit::Contain, Center, Center), (0, 4, 16, 8));
    assert_eq!(rect(ImageFit::Contain, Start, End), (0, 8, 16, 8));
    assert_eq!(rect(ImageFit::Cover, Center, Center), (-8, 0, 32, 16));
    assert_eq!(rect(ImageFit::Cover, End, Start), (-16, 0, 32, 16));
    assert_eq!(rect(ImageFit::Fill, End, End), (0, 0, 16, 16));
    assert_eq!(rect(ImageFit::None, Center, Center), (6, 7, 4, 2));
    assert_eq!(rect(ImageFit::None, End, Start), (12, 0, 4, 2));
    // A tall image in a wide area is limited by the height.
    let tall = fit_rect((1, 4), (40, 8), ImageFit::Contain, Center, Center);
    assert_eq!((tall.x, tall.y, tall.width, tall.height), (19, 0, 2, 8));
}

#[test]
fn resampling_averages_and_scales() {
    let image = quadrants();
    let layout = ImageLayout::default();
    // Down to one sample per quadrant.
    assert_eq!(
        resample(image.pixels(), (2, 2), (1, 1), layout),
        vec![RED, GREEN, BLUE, CLEAR]
    );
    // One sample averages all pixels with premultiplied alpha: the transparent
    // quadrant lowers the alpha without darkening the colors.
    assert_eq!(
        resample(image.pixels(), (1, 1), (1, 1), layout),
        vec![[85, 85, 85, 191]]
    );
    // Upscaling repeats source pixels.
    let up = resample(image.pixels(), (8, 8), (1, 1), layout);
    assert_eq!(up[0], RED);
    assert_eq!(up[3], RED);
    assert_eq!(up[4], GREEN);
    assert_eq!(up[63], CLEAR);
    // Samples outside a contained image stay transparent.
    let pair = Image::decode(PAIR_RGB).unwrap();
    let letterboxed = resample(pair.pixels(), (2, 2), (1, 1), layout);
    assert_eq!(
        letterboxed,
        vec![[0, 0, 0, 255], [255, 255, 255, 255], CLEAR, CLEAR]
    );
}

#[test]
fn subcell_fallbacks_are_deterministic() {
    let image = quadrants();
    let layout = ImageLayout::default();
    let half = image_cells(
        image.pixels(),
        (2, 1),
        (8, 16),
        ImageCellMode::HalfBlock,
        layout,
    );
    assert_eq!(
        (half[0].bits, half[0].foreground, half[0].background),
        (1, Some([255, 0, 0]), Some([0, 0, 255]))
    );
    assert_eq!(
        (half[1].bits, half[1].foreground, half[1].background),
        (1, Some([0, 255, 0]), None)
    );

    // Two quadrant cells of four pixels each: the left cell holds red over
    // blue, split into two colors; the right one green over transparency.
    let quadrant = image_cells(
        image.pixels(),
        (2, 1),
        (8, 16),
        ImageCellMode::Quadrant,
        layout,
    );
    assert_eq!(
        (
            quadrant[0].bits,
            quadrant[0].foreground,
            quadrant[0].background
        ),
        (0b0011, Some([255, 0, 0]), Some([0, 0, 255]))
    );
    assert_eq!(
        (
            quadrant[1].bits,
            quadrant[1].foreground,
            quadrant[1].background
        ),
        (0b0011, Some([0, 255, 0]), None)
    );
    let mixed = Image::from_rgba(2, 2, [RED, GREEN, RED, GREEN].concat()).unwrap();
    let split = image_cells(
        mixed.pixels(),
        (1, 1),
        (8, 16),
        ImageCellMode::Quadrant,
        ImageLayout {
            fit: ImageFit::Fill,
            ..layout
        },
    );
    assert_eq!(split[0].bits, 0b0101);
    assert_eq!(split[0].foreground, Some([255, 0, 0]));
    assert_eq!(split[0].background, Some([0, 255, 0]));

    // Braille lights the brighter dots in one color.
    let braille = image_cells(
        mixed.pixels(),
        (1, 1),
        (8, 16),
        ImageCellMode::Braille,
        ImageLayout {
            fit: ImageFit::Fill,
            ..layout
        },
    );
    assert_eq!(braille[0].bits, 0b1010_1010);
    assert_eq!(braille[0].foreground, Some([0, 255, 0]));
}

#[test]
fn the_alloc_only_buffer_paints_half_blocks() {
    let image = quadrants();
    let mut buffer = CellBuffer::new(termite_render::Size::new(4, 1)).unwrap();
    let bounds = Rect::new(1, 0, 2, 1);
    buffer.paint_image(image.pixels(), bounds, bounds, ImageLayout::default());
    let symbols: String = buffer
        .cells()
        .iter()
        .map(|cell| cell.symbol.as_str())
        .collect();
    assert_eq!(symbols, " ▀▀ ");
    assert_eq!(buffer.cells()[1].style.foreground, Color::Rgb(255, 0, 0));
    assert_eq!(buffer.cells()[1].style.background, Color::Rgb(0, 0, 255));
    assert_eq!(buffer.cells()[2].style.background, Color::Default);
}

#[test]
fn protocol_encoders_emit_exact_bytes() {
    let red = kitty_sequence(7, 1, 1, &RED, 1, 1);
    assert_eq!(
        red,
        b"\x1b_Ga=T,f=32,s=1,v=1,i=7,c=1,r=1,C=1,q=2;/wAA/w==\x1b\\".to_vec()
    );
    assert_eq!(kitty_delete(7), b"\x1b_Ga=d,d=I,i=7,q=2\x1b\\".to_vec());

    // Large payloads travel in 4096-byte chunks.
    let wide = vec![255_u8; 4 * 2000];
    let chunked = String::from_utf8(kitty_sequence(3, 2000, 1, &wide, 10, 1)).unwrap();
    let parts: Vec<&str> = chunked
        .split("\x1b\\")
        .filter(|part| !part.is_empty())
        .collect();
    assert_eq!(parts.len(), 3);
    assert!(parts[0].starts_with("\x1b_Ga=T,f=32,s=2000,v=1,i=3,c=10,r=1,C=1,q=2,m=1;"));
    assert!(parts[1].starts_with("\x1b_Gm=1;"));
    assert!(parts[2].starts_with("\x1b_Gm=0;"));
    let payload: String = parts
        .iter()
        .map(|part| part.split_once(';').unwrap().1)
        .collect();
    assert_eq!(payload, base64(&wide));
    assert_eq!(parts[0].split_once(';').unwrap().1.len(), 4096);

    assert_eq!(
        iterm2_sequence(b"PNGDATA", 3, 2),
        b"\x1b]1337;File=inline=1;size=7;width=3;height=2;preserveAspectRatio=0;doNotMoveCursor=1:UE5HREFUQQ==\x07".to_vec()
    );

    let square = [RED, GREEN, BLUE, CLEAR].concat();
    assert_eq!(
        String::from_utf8(sixel_sequence(2, 2, &square)).unwrap(),
        "\x1bP0;1;0q\"1;1;2;2#5;2;0;0;100#30;2;0;100;0#180;2;100;0;0#5A$#30?@$#180@\x1b\\"
    );
    // Runs longer than three repeat, and rows below six start a new band.
    let column = [RED; 7].concat();
    assert_eq!(
        String::from_utf8(sixel_sequence(1, 7, &column)).unwrap(),
        "\x1bP0;1;0q\"1;1;1;7#180;2;100;0;0#180~-#180@\x1b\\"
    );
    let row = [RED; 5].concat();
    assert_eq!(
        String::from_utf8(sixel_sequence(5, 1, &row)).unwrap(),
        "\x1bP0;1;0q\"1;1;5;1#180;2;100;0;0#180!5@\x1b\\"
    );
}

#[test]
fn headless_sessions_paint_the_half_block_fallback() {
    let mut session = Session::headless(Size::new(2, 1), Theme::default()).unwrap();
    session
        .submit(Node::image(
            1,
            ImageView::new(quadrants()).with_alt("quadrants"),
        ))
        .unwrap();
    let frame = session.draw().unwrap();
    assert_eq!(symbols(&frame, 0), "▀▀");
    let first = frame.cell(0, 0).unwrap();
    assert_eq!(first.style.foreground, Color::Rgb(255, 0, 0));
    assert_eq!(first.style.background, Color::Rgb(0, 0, 255));
    let second = frame.cell(1, 0).unwrap();
    assert_eq!(second.style.foreground, Color::Rgb(0, 255, 0));
    assert_eq!(second.style.background, Color::Default);

    let state = session.image_state(1).unwrap().unwrap();
    assert_eq!(state.protocol, ImageProtocol::Cells);
    assert!(!state.graphics && !state.covered);
    assert_eq!(state.cells, [2, 1]);
    assert_eq!(state.pixels, [2, 2]);
    assert_eq!(state.cell_pixels, [8, 16]);
    assert_eq!(state.alt, "quadrants");
    assert!(session.image_state(99).unwrap().is_none());
}

#[test]
fn images_follow_the_layout_when_the_viewport_resizes() {
    let mut session = Session::headless(Size::new(4, 2), Theme::default()).unwrap();
    let view = ImageView::new(quadrants()).with_fallback(ImageCellMode::Quadrant);
    session.submit(Node::image(1, view)).unwrap();
    let frame = session.draw().unwrap();
    // 4x2 cells are 32x32 units, so the square image fills them all.
    assert_eq!(symbols(&frame, 0), "████");
    assert_eq!(symbols(&frame, 1), "██  ");
    assert_eq!(session.image_state(1).unwrap().unwrap().cells, [4, 2]);

    session
        .inject_interaction(InteractionInput::Resize {
            columns: 2,
            rows: 1,
        })
        .unwrap();
    session
        .poll_interaction(std::time::Duration::ZERO)
        .map(outcome)
        .unwrap();
    let frame = session.draw().unwrap();
    // 2x1 cells are 16x16 units: each cell shows one column of quadrants.
    assert_eq!(symbols(&frame, 0), "▀▀");
    assert_eq!(
        frame.cell(0, 0).unwrap().style.background,
        Color::Rgb(0, 0, 255)
    );
    assert_eq!(session.image_state(1).unwrap().unwrap().cells, [2, 1]);
}

#[test]
fn intrinsic_size_keeps_the_aspect_ratio() {
    let mut session = Session::headless(Size::new(20, 8), Theme::default()).unwrap();
    // 16x8 pixels at 20 columns of 8x16 pixels keep their 2:1 shape: 160x80
    // pixels are five rows.
    let wide = Image::from_rgba(16, 8, [RED; 128].concat()).unwrap();
    session
        .submit(Node::column(
            1,
            vec![
                Node::image(2, ImageView::new(wide.clone())),
                Node::label(3, "below"),
                Node::image(4, ImageView::new(wide).with_size(Some(4), Some(1))),
            ],
        ))
        .unwrap();
    let frame = session.draw().unwrap();
    let bounds = |key| {
        let bounds = frame
            .geometry()
            .iter()
            .find(|entry| entry.key == key)
            .unwrap()
            .bounds;
        (bounds.width, bounds.height)
    };
    assert_eq!(bounds(2), (20, 5));
    assert_eq!(symbols(&frame, 5).trim_end(), "below");
    assert_eq!(bounds(4).1, 1);
    assert_eq!(symbols(&frame, 0), "█".repeat(20));
}

#[test]
fn covered_and_clipped_images_report_their_visible_cells() {
    let mut session = Session::headless(Size::new(6, 3), Theme::default()).unwrap();
    let image = || {
        Node::image(
            2,
            ImageView::new(quadrants()).with_protocol(ImageProtocol::Kitty),
        )
    };
    session
        .submit(Node::layers(
            1,
            image(),
            vec![Layer {
                x: 1,
                y: 1,
                size: Size::new(2, 1),
                node: Node::label(3, "hi"),
            }],
        ))
        .unwrap();
    let state = session.image_state(2).unwrap().unwrap();
    assert_eq!(state.protocol, ImageProtocol::Kitty);
    assert!(state.covered && !state.graphics);
    // SVG export only embeds unobstructed images.
    assert!(!session.draw().unwrap().snapshot_svg().contains("<image"));

    session.submit(image()).unwrap();
    let state = session.image_state(2).unwrap().unwrap();
    assert!(!state.covered && state.graphics);
    assert_eq!(state.pixels, [48, 48]);

    // A scroll region clips the image to its viewport.
    session
        .submit(Node::scroll(
            1,
            Size::new(6, 6),
            0,
            2,
            Node::image(2, ImageView::new(quadrants()).with_size(Some(6), Some(6))),
        ))
        .unwrap();
    let state = session.image_state(2).unwrap().unwrap();
    assert_eq!(state.cells, [6, 6]);
    assert_eq!(state.visible.y, 0);
    assert_eq!(state.visible.height, 3);
    assert!(!state.covered);
}

#[test]
fn svg_export_embeds_unobstructed_images() {
    let mut session = Session::headless(Size::new(4, 2), Theme::default()).unwrap();
    session
        .submit(Node::image(
            1,
            ImageView::new(quadrants()).with_alt("four <colors>"),
        ))
        .unwrap();
    let svg = session.draw().unwrap().snapshot_svg();
    let data = format!("href=\"data:image/png;base64,{}\"", base64(QUADRANTS));
    assert!(svg.contains(&data), "{svg}");
    assert!(
        svg.contains("x=\"0\" y=\"0\" width=\"32\" height=\"32\" preserveAspectRatio=\"none\"")
    );
    assert!(svg.contains("<title>four &lt;colors&gt;</title>"));
    // The cell fallback is still exported under the image.
    assert!(svg.contains("▀") || svg.contains("█"));

    // Forcing cells keeps the export to text cells.
    session
        .submit(Node::image(
            1,
            ImageView::new(quadrants()).with_protocol(ImageProtocol::Cells),
        ))
        .unwrap();
    assert!(!session.draw().unwrap().snapshot_svg().contains("<image"));

    // Images built from pixels are embedded as PNG.
    let pixels = Image::from_rgba(1, 1, RED.to_vec()).unwrap();
    session
        .submit(Node::image(1, ImageView::new(pixels)))
        .unwrap();
    let svg = session.draw().unwrap().snapshot_svg();
    let start = svg.find("data:image/png;base64,").unwrap() + 22;
    let end = start + svg[start..].find('"').unwrap();
    let png = decode_base64(&svg[start..end]);
    let decoded = Image::decode(&png).unwrap();
    assert_eq!(pixel(decoded.pixels(), 0, 0), RED);
}

fn decode_base64(text: &str) -> Vec<u8> {
    let value = |byte: u8| match byte {
        b'A'..=b'Z' => byte - b'A',
        b'a'..=b'z' => byte - b'a' + 26,
        b'0'..=b'9' => byte - b'0' + 52,
        b'+' => 62,
        _ => 63,
    };
    let bytes: Vec<u8> = text
        .bytes()
        .filter(|byte| *byte != b'=')
        .map(value)
        .collect();
    let mut output = Vec::new();
    for chunk in bytes.chunks(4) {
        let joined = chunk.iter().enumerate().fold(0_u32, |acc, (index, &six)| {
            acc | u32::from(six) << (18 - 6 * index)
        });
        for index in 0..chunk.len() - 1 {
            output.push((joined >> (16 - 8 * index)) as u8);
        }
    }
    output
}

#[test]
fn scene_images_report_state_and_options() {
    let mut session = Session::headless(Size::new(2, 1), Theme::default()).unwrap();
    let data = base64(QUADRANTS);
    run(
        &mut session,
        json!({"op": "submit", "root": {"kind": "image", "key": 1, "data": data, "alt": "test", "fit": "fill"}}),
    );
    let state = run(&mut session, json!({"op": "widget_state", "key": 1}));
    assert_eq!(state["kind"], "image");
    assert_eq!(state["protocol"], "cells");
    assert_eq!(state["requested"], "auto");
    assert_eq!(state["fit"], "fill");
    assert_eq!(state["fallback"], "half_block");
    assert_eq!(state["format"], "png");
    assert_eq!(state["image"], json!([4, 4]));
    assert_eq!(state["alt"], "test");

    let options = run(
        &mut session,
        json!({"op": "image_options", "protocol": "sixel"}),
    );
    assert_eq!(
        options,
        json!({"protocol": "sixel", "detected": "cells", "file_access": false})
    );
    let state = run(&mut session, json!({"op": "widget_state", "key": 1}));
    assert_eq!(
        (state["protocol"].clone(), state["graphics"].clone()),
        (json!("sixel"), json!(true))
    );
    assert_eq!(state["pixels"], json!([16, 16]));
    let options = run(&mut session, json!({"op": "image_options"}));
    assert_eq!(options["protocol"], "cells");

    // Bad image data is an error, not a broken node.
    for root in [
        json!({"kind": "image", "key": 1, "data": "!!"}),
        json!({"kind": "image", "key": 1}),
        json!({"kind": "image", "key": 1, "data": data, "path": "a.png"}),
        json!({"kind": "image", "key": 1, "data": data, "columns": 0}),
        json!({"kind": "image", "key": 1, "data": data, "protocol": "browser"}),
    ] {
        let request = json!({"op": "submit", "root": root}).to_string();
        assert!(document::execute(&mut session, &request).is_err(), "{root}");
    }
}

#[test]
fn scene_file_paths_need_an_opt_in_root() {
    let directory = std::env::temp_dir().join(format!("termite-images-{}", std::process::id()));
    let inner = directory.join("inner");
    std::fs::create_dir_all(&inner).unwrap();
    std::fs::write(inner.join("quadrants.png"), QUADRANTS).unwrap();
    std::fs::write(directory.join("secret.png"), QUADRANTS).unwrap();
    let mut session = Session::headless(Size::new(2, 1), Theme::default()).unwrap();
    let submit = |session: &mut Session, path: &str| {
        let request = json!({"op": "submit", "root": {"kind": "image", "key": 1, "path": path}});
        document::execute(session, &request.to_string())
    };

    // File access is off by default.
    let denied = submit(&mut session, "quadrants.png").unwrap_err();
    assert!(
        root_cause(&denied).contains("file access is disabled"),
        "{denied:?}"
    );

    let options = run(
        &mut session,
        json!({"op": "image_options", "file_root": inner.to_str().unwrap()}),
    );
    assert_eq!(options["file_access"], true);
    submit(&mut session, "quadrants.png").unwrap();
    assert_eq!(symbols(&session.draw().unwrap(), 0), "▀▀");

    // Paths cannot leave the root, by traversal or absolute path.
    for escape in [
        "../secret.png".to_string(),
        directory.join("secret.png").to_str().unwrap().to_string(),
        "missing.png".to_string(),
    ] {
        let error = submit(&mut session, &escape).unwrap_err();
        assert!(
            matches!(
                error,
                document::DocumentError::Runtime(Error::InvalidImage(ImageError::FileAccess(_)))
            ),
            "{escape}: {error}"
        );
    }
    // The root must be a directory.
    let request =
        json!({"op": "image_options", "file_root": inner.join("quadrants.png").to_str().unwrap()});
    assert!(document::execute(&mut session, &request.to_string()).is_err());
    run(&mut session, json!({"op": "image_options"}));
    assert!(submit(&mut session, "quadrants.png").is_err());
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
fn session_protocol_overrides_apply_to_auto_images_only() {
    let mut session = Session::headless(Size::new(4, 2), Theme::default()).unwrap();
    assert_eq!(session.image_protocol(), ImageProtocol::Cells);
    session
        .submit(Node::row(
            1,
            vec![
                Node::image(2, ImageView::new(quadrants())),
                Node::image(
                    3,
                    ImageView::new(quadrants()).with_protocol(ImageProtocol::Iterm2),
                ),
            ],
        ))
        .unwrap();
    session
        .set_image_protocol(Some(ImageProtocol::Kitty))
        .unwrap();
    assert_eq!(
        session.image_state(2).unwrap().unwrap().protocol,
        ImageProtocol::Kitty
    );
    assert_eq!(
        session.image_state(3).unwrap().unwrap().protocol,
        ImageProtocol::Iterm2
    );
    session.set_image_protocol(None).unwrap();
    assert_eq!(
        session.image_state(2).unwrap().unwrap().protocol,
        ImageProtocol::Cells
    );
    assert_eq!(session.detected_image_protocol(), ImageProtocol::Cells);
}

/// The innermost error of a chain: the specific message that `Display`
/// leaves to `source()`.
fn root_cause(error: &(dyn std::error::Error + 'static)) -> String {
    let mut cause = error;
    while let Some(next) = cause.source() {
        cause = next;
    }
    cause.to_string()
}

/// What a polled input did, or `Event::Idle` when nothing arrived.
fn outcome(routed: Option<termite::RoutedInput>) -> termite::Event {
    routed.map_or(termite::Event::Idle, |routed| routed.outcome)
}
