//! Logical snapshot export and owner-thread stylesheet diagnostics.

use std::{
    collections::VecDeque,
    fmt::Write,
    fs,
    io::Read,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::{Color, Error, Key, RenderedFrame, Session, Underline};

const DIAGNOSTIC_LIMIT: usize = 64;
const STYLESHEET_LIMIT: u64 = 1_048_576;
const CELL_WIDTH: u32 = 8;
const CELL_HEIGHT: u32 = 16;

/// How serious a [`Diagnostic`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DiagnosticLevel {
    /// Information.
    Info,
    /// A warning.
    Warning,
    /// An error.
    Error,
}

/// A message for the application author, such as a stylesheet error.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Diagnostic {
    /// How serious it is.
    pub level: DiagnosticLevel,
    /// The message.
    pub message: String,
    /// The component it concerns, if any.
    pub key: Option<Key>,
    /// The mount generation of that component.
    pub generation: Option<u64>,
    /// The file it concerns, such as a watched stylesheet.
    pub source: Option<PathBuf>,
    /// The line in that file, from 1.
    pub line: Option<usize>,
    /// The column in that file, from 1.
    pub column: Option<usize>,
}

#[derive(Default)]
pub(crate) struct Authoring {
    watch: Option<Watch>,
    diagnostics: VecDeque<Diagnostic>,
}

struct Watch {
    path: PathBuf,
    seen: Option<Result<String, String>>,
}

impl Authoring {
    fn push(&mut self, event: Diagnostic) {
        if self.diagnostics.len() == DIAGNOSTIC_LIMIT {
            self.diagnostics.pop_front();
        }
        self.diagnostics.push_back(event);
    }
}

impl Session {
    pub(crate) fn inspect_frame(&mut self) -> Result<&RenderedFrame, Error> {
        self.ensure_open()?;
        self.refresh_stylesheet();
        self.refresh_frame()?;
        if self.devtools_overlay() {
            // Inspection reads the frame the terminal shows, with the inspector overlay.
            let frame = self.present_devtools(self.frame.clone().expect("frame refreshed"));
            let devtools = self
                .devtools
                .as_deref_mut()
                .expect("overlay needs devtools");
            return Ok(devtools.presented.insert(frame));
        }
        Ok(self.frame.as_ref().expect("frame refreshed"))
    }

    /// Watch a regular UTF-8 file for stylesheet changes during draw or diagnostic polling.
    pub fn watch_stylesheet(&mut self, path: impl Into<PathBuf>) -> Result<(), Error> {
        self.ensure_open()?;
        self.authoring.watch = Some(Watch {
            path: path.into(),
            seen: None,
        });
        self.refresh_stylesheet();
        Ok(())
    }

    /// Stop watching the stylesheet file.
    pub fn unwatch_stylesheet(&mut self) -> Result<(), Error> {
        self.ensure_open()?;
        self.authoring.watch = None;
        Ok(())
    }

    /// Report a diagnostic, optionally about the mounted component `key`.
    pub fn report_diagnostic(
        &mut self,
        level: DiagnosticLevel,
        message: impl Into<String>,
        key: Option<Key>,
    ) -> Result<(), Error> {
        self.ensure_open()?;
        let id = key.map(|key| self.task_owner(key)).transpose()?;
        self.authoring.push(Diagnostic {
            level,
            message: message.into(),
            key,
            generation: id.map(|owner| owner.generation),
            source: None,
            line: None,
            column: None,
        });
        Ok(())
    }

    /// Read the next diagnostic, oldest first. Reloads a watched stylesheet first.
    pub fn poll_diagnostic(&mut self) -> Result<Option<Diagnostic>, Error> {
        self.ensure_open()?;
        self.refresh_stylesheet();
        Ok(self.authoring.diagnostics.pop_front())
    }

    pub(crate) fn refresh_stylesheet(&mut self) {
        let Some(mut watch) = self.authoring.watch.take() else {
            return;
        };
        let content = read_stylesheet(&watch.path);
        if watch.seen.as_ref() != Some(&content) {
            self.reload_stylesheet(content.as_deref(), Some(watch.path.clone()));
            watch.seen = Some(content);
        }
        self.authoring.watch = Some(watch);
    }

    /// Apply stylesheet source as a watched file reload does: an invalid
    /// source keeps the last valid stylesheet, and either way the session
    /// queues a diagnostic, which is also returned.
    pub(crate) fn reload_stylesheet(
        &mut self,
        content: Result<&str, &String>,
        source: Option<PathBuf>,
    ) -> Diagnostic {
        let mut diagnostic = Diagnostic {
            level: DiagnosticLevel::Info,
            message: String::from("stylesheet reloaded"),
            key: None,
            generation: None,
            source,
            line: None,
            column: None,
        };
        match content {
            Ok(css) => {
                if let Err(error) = self.set_stylesheet(css) {
                    diagnostic.level = DiagnosticLevel::Error;
                    diagnostic.message = error.detail();
                    if let Error::InvalidStyle(error) = error {
                        let (line, column) = location(css, error.offset);
                        diagnostic.line = Some(line);
                        diagnostic.column = Some(column);
                    }
                }
            }
            Err(message) => {
                diagnostic.level = DiagnosticLevel::Error;
                diagnostic.message.clone_from(message);
            }
        }
        self.authoring.push(diagnostic.clone());
        diagnostic
    }
}

fn read_stylesheet(path: &Path) -> Result<String, String> {
    let metadata = fs::metadata(path).map_err(|error| error.to_string())?;
    if !metadata.is_file() || metadata.len() > STYLESHEET_LIMIT {
        return Err(String::from(
            "stylesheet source must be a regular file of at most 1 MiB",
        ));
    }
    let mut source = String::new();
    fs::File::open(path)
        .map_err(|error| error.to_string())?
        .take(STYLESHEET_LIMIT + 1)
        .read_to_string(&mut source)
        .map_err(|error| error.to_string())?;
    if source.len() as u64 > STYLESHEET_LIMIT {
        return Err(String::from("stylesheet source exceeds 1 MiB"));
    }
    Ok(source)
}

/// The 1-based line and column of a byte offset; the column counts grapheme
/// clusters, so a letter with combining marks or an emoji sequence is one.
fn location(text: &str, offset: usize) -> (usize, usize) {
    let (mut line, mut column) = (1, 1);
    for (_, cluster) in crate::text::clusters(text).take_while(|(index, _)| *index < offset) {
        if matches!(cluster, "\n" | "\r\n") {
            line += 1;
            column = 1;
        } else {
            column += 1;
        }
    }
    (line, column)
}

impl RenderedFrame {
    /// Export the logical cells with a fixed palette and monospace cell metrics.
    pub fn snapshot_svg(&self) -> String {
        let size = self.size();
        let width = u32::from(size.columns) * CELL_WIDTH;
        let height = u32::from(size.rows) * CELL_HEIGHT;
        let mut svg = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}\" height=\"{height}\" viewBox=\"0 0 {width} {height}\">"
        );
        write!(
            svg,
            "<rect width=\"{width}\" height=\"{height}\" fill=\"#000000\"/>"
        )
        .expect("String write");
        for row in 0..size.rows {
            for column in 0..size.columns {
                let cell = self.cell(column, row).expect("frame bounds");
                if cell.width() == 0 {
                    continue;
                }
                let x = u32::from(column) * CELL_WIDTH;
                let y = u32::from(row) * CELL_HEIGHT;
                let width = u32::from(cell.width()) * CELL_WIDTH;
                let attributes = self.text_attributes(column, row).expect("frame bounds");
                let mut foreground = display_rgb(cell.style().foreground, true);
                let mut background = display_rgb(cell.style().background, false);
                if attributes.reverse {
                    std::mem::swap(&mut foreground, &mut background);
                }
                if attributes.dim {
                    foreground = std::array::from_fn(|i| {
                        ((65 * u16::from(foreground[i]) + 35 * u16::from(background[i]) + 50) / 100)
                            as u8
                    });
                }
                if cell.style().background != Color::Default || attributes.reverse {
                    let fill = hex_color(background);
                    write!(svg, "<rect x=\"{x}\" y=\"{y}\" width=\"{width}\" height=\"{CELL_HEIGHT}\" fill=\"{fill}\"/>").expect("String write");
                }
                if attributes.hidden
                    || (cell.symbol() == " "
                        && !attributes.overline
                        && !attributes.strike
                        && attributes.underline == Underline::None)
                {
                    continue;
                }
                let fill = hex_color(foreground);
                if cell.symbol() != " " {
                    let weight = if cell.style().bold { "bold" } else { "normal" };
                    let italic = if attributes.italic {
                        " font-style=\"italic\""
                    } else {
                        ""
                    };
                    write!(svg, "<clipPath id=\"termite-cell-{column}-{row}-{width}\"><rect x=\"{x}\" y=\"{y}\" width=\"{width}\" height=\"{CELL_HEIGHT}\"/></clipPath>").expect("String write");
                    write!(svg, "<text clip-path=\"url(#termite-cell-{column}-{row}-{width})\" x=\"{x}\" y=\"{}\" fill=\"{fill}\" font-family=\"monospace\" font-size=\"14\" font-weight=\"{weight}\"{italic} textLength=\"{width}\" lengthAdjust=\"spacingAndGlyphs\">", y + 13).expect("String write");
                    escape_xml(&mut svg, cell.symbol());
                    svg.push_str("</text>");
                }
                for (enabled, offset) in [(attributes.overline, 2), (attributes.strike, 8)] {
                    if enabled {
                        svg_line(&mut svg, x, y + offset, width, &fill);
                    }
                }
                if attributes.underline != Underline::None {
                    let underline = match attributes.underline_color {
                        Color::Default => fill,
                        color => css_color(color, true),
                    };
                    svg_line(&mut svg, x, y + 15, width, &underline);
                    if attributes.underline == Underline::Double {
                        svg_line(&mut svg, x, y + 13, width, &underline);
                    }
                }
            }
        }
        for placement in self.image_placements() {
            if placement.view.protocol() == crate::ImageProtocol::Cells
                || placement.visible.empty()
                || !placement.unobstructed(self)
            {
                continue;
            }
            svg_image(&mut svg, placement);
        }
        svg.push_str("</svg>");
        svg
    }
}

/// Embed the real image over its cell fallback, clipped to its visible cells.
fn svg_image(svg: &mut String, placement: &crate::image::ImagePlacement) {
    let view = &placement.view;
    let visible = placement.visible;
    let [image_x, image_y, image_width, image_height] =
        placement.pixel_rect((CELL_WIDTH, CELL_HEIGHT));
    let id = format!(
        "termite-image-{}-{}-{}",
        placement.key, visible.x, visible.y
    );
    let (x, y) = (
        i64::from(visible.x) * i64::from(CELL_WIDTH),
        i64::from(visible.y) * i64::from(CELL_HEIGHT),
    );
    let (width, height) = (
        u32::from(visible.width) * CELL_WIDTH,
        u32::from(visible.height) * CELL_HEIGHT,
    );
    write!(
        svg,
        "<clipPath id=\"{id}\"><rect x=\"{x}\" y=\"{y}\" width=\"{width}\" height=\"{height}\"/></clipPath>"
    )
    .expect("String write");
    write!(
        svg,
        "<image clip-path=\"url(#{id})\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" preserveAspectRatio=\"none\" href=\"{}\">",
        image_x,
        image_y,
        image_width,
        image_height,
        view.image().data_uri(),
    )
    .expect("String write");
    if !view.alt().is_empty() {
        svg.push_str("<title>");
        escape_xml(svg, view.alt());
        svg.push_str("</title>");
    }
    svg.push_str("</image>");
}

pub(crate) fn css_color(color: Color, foreground: bool) -> String {
    hex_color(display_rgb(color, foreground))
}

fn display_rgb(color: Color, foreground: bool) -> [u8; 3] {
    color.rgb().unwrap_or([if foreground { 255 } else { 0 }; 3])
}

fn hex_color([red, green, blue]: [u8; 3]) -> String {
    format!("#{red:02x}{green:02x}{blue:02x}")
}

fn svg_line(output: &mut String, x: u32, y: u32, width: u32, fill: &str) {
    write!(
        output,
        "<rect x=\"{x}\" y=\"{y}\" width=\"{width}\" height=\"1\" fill=\"{fill}\"/>"
    )
    .expect("String write");
}

fn escape_xml(output: &mut String, text: &str) {
    for ch in text.chars() {
        match ch {
            '&' => output.push_str("&amp;"),
            '<' => output.push_str("&lt;"),
            '>' => output.push_str("&gt;"),
            '\u{fffe}' | '\u{ffff}' => output.push('�'),
            other => output.push(other),
        }
    }
}
