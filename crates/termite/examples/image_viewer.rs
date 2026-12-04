//! An inline image viewer.
//!
//! `cargo run --example image_viewer [FILE.png|FILE.jpg]` shows a PNG or JPEG,
//! or a generated picture without a file. Kitty, iTerm2 and Sixel terminals
//! show the real image; every other terminal shows half-block cells.
//! `f` cycles the fit, `c` cycles the cell fallback, `q` or Escape exits.
//! `TERMITE_IMAGE_PROTOCOL=kitty|iterm2|sixel|cells` forces a protocol.
//! `--svg` prints a fixed frame with the image embedded.

use std::time::Duration;

use termite::{
    Event, Image, ImageCellMode, ImageFit, ImageView, InteractionInput, KeyPhase, KeySymbol, Node,
    Session, Size, Theme,
};

const CSS: &str = "
#title { color: #e8c170; text-style: bold; }
#picture { height: 1fr; border: round #5a6a8a; }
#hint { color: #8a93a6; }
";

const FITS: [ImageFit; 4] = [
    ImageFit::Contain,
    ImageFit::Cover,
    ImageFit::Fill,
    ImageFit::None,
];
const FALLBACKS: [ImageCellMode; 3] = [
    ImageCellMode::HalfBlock,
    ImageCellMode::Quadrant,
    ImageCellMode::Braille,
];

/// A dusk landscape: a sky gradient, a sun, two mountain ridges and a lake.
fn generated() -> Image {
    let (width, height) = (192_u32, 120_u32);
    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    let mix = |a: [f32; 3], b: [f32; 3], t: f32| -> [f32; 3] {
        std::array::from_fn(|index| a[index] + (b[index] - a[index]) * t.clamp(0.0, 1.0))
    };
    for y in 0..height {
        for x in 0..width {
            let (fx, fy) = (x as f32 / width as f32, y as f32 / height as f32);
            let horizon = 0.62;
            let mut color = mix([28.0, 30.0, 82.0], [246.0, 140.0, 92.0], fy / horizon);
            let sun = ((fx - 0.68).powi(2) * 2.6 + (fy - 0.42).powi(2)).sqrt();
            if sun < 0.11 {
                color = mix([255.0, 236.0, 160.0], [255.0, 190.0, 110.0], sun / 0.11);
            }
            let far = horizon - 0.18 * (fx * 7.0).sin().abs() * (1.0 - fx * 0.4) - 0.04;
            let near = horizon - 0.12 * ((fx * 4.0 + 1.3).sin() * 0.5 + 0.5);
            if fy > far {
                color = [72.0, 58.0, 110.0];
            }
            if fy > near {
                color = [38.0, 34.0, 70.0];
            }
            if fy > horizon {
                // The lake mirrors the sky, darker and rippled.
                let mirrored = 2.0 * horizon - fy;
                let ripple = ((fy * 90.0).sin() * 0.5 + 0.5) * 0.25;
                let sky = mix([28.0, 30.0, 82.0], [246.0, 140.0, 92.0], mirrored / horizon);
                color = mix(sky, [20.0, 24.0, 50.0], 0.45 + ripple);
                if (fx - 0.68).abs() < 0.05 * (1.0 - (fy - horizon) * 2.0) && ripple < 0.12 {
                    color = [250.0, 200.0, 130.0];
                }
            }
            pixels.extend(color.map(|channel| channel as u8));
            pixels.push(255);
        }
    }
    Image::from_rgba(width, height, pixels).expect("generated image")
}

fn view(image: &Image, name: &str, fit: ImageFit, fallback: ImageCellMode, protocol: &str) -> Node {
    let picture = ImageView::new(image.clone())
        .with_fit(fit)
        .with_fallback(fallback)
        .with_alt(name);
    Node::column(
        1,
        vec![
            Node::label(
                2,
                format!(
                    "{name} · {}x{} · fit {} · {protocol}",
                    image.width(),
                    image.height(),
                    format!("{fit:?}").to_lowercase()
                ),
            )
            .identified("title"),
            Node::image(3, picture).identified("picture"),
            Node::label(
                4,
                format!(
                    "f fit · c cells ({}) · q quit",
                    format!("{fallback:?}").to_lowercase()
                ),
            )
            .identified("hint"),
        ],
    )
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let svg = std::env::args().any(|arg| arg == "--svg");
    let path = std::env::args().skip(1).find(|arg| !arg.starts_with("--"));
    let (image, name) = match &path {
        Some(path) => (Image::decode(&std::fs::read(path)?)?, path.clone()),
        None => (generated(), "Dusk".to_string()),
    };
    let mut session = if svg {
        Session::headless(Size::new(60, 20), Theme::default())?
    } else {
        Session::live(Theme::default())?
    };
    session.set_stylesheet(CSS)?;
    let protocol = session.image_protocol().as_str();
    let (mut fit, mut fallback) = (0, 0);
    session.submit(view(
        &image,
        &name,
        FITS[fit],
        FALLBACKS[fallback],
        protocol,
    ))?;
    loop {
        let frame = session.draw()?;
        if svg {
            println!("{}", frame.snapshot_svg());
            break;
        }
        let Some(routed) = session.poll_interaction(Duration::from_millis(100))? else {
            continue;
        };
        if matches!(routed.outcome, Event::Quit) {
            break;
        }
        if let InteractionInput::Key {
            key,
            phase: KeyPhase::Press,
            ..
        } = routed.input
        {
            match key {
                KeySymbol::Character('q') | KeySymbol::Escape => break,
                KeySymbol::Character('f') => fit = (fit + 1) % FITS.len(),
                KeySymbol::Character('c') => fallback = (fallback + 1) % FALLBACKS.len(),
                _ => continue,
            }
            session.submit(view(
                &image,
                &name,
                FITS[fit],
                FALLBACKS[fallback],
                protocol,
            ))?;
        }
    }
    session.close()?;
    Ok(())
}
