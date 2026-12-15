//! WCAG 2.x contrast ratios, palette checks and frame audits.
//!
//! The formulas follow WCAG 2.x: sRGB channels are linearized with the
//! 0.04045 threshold and the 2.4 exponent, weighted 0.2126, 0.7152 and
//! 0.0722 into a relative luminance, and two luminances give the ratio
//! `(lighter + 0.05) / (darker + 0.05)`, from 1 to 21. Terminal cells are
//! never "large text", so text needs 4.5:1 for AA and 7:1 for AAA, and
//! non-text indicators such as focus outlines and borders need 3:1.
//!
//! ```
//! use termite::contrast::{self, Level};
//!
//! let ratio = contrast::ratio([0x77, 0x77, 0x77], [0xff, 0xff, 0xff]);
//! assert_eq!(format!("{ratio:.2}"), "4.48");
//! assert_eq!(contrast::level(ratio), None);
//! assert!(Level::Aa.passes(contrast::ratio([0, 0, 0], [0xff, 0xff, 0xff])));
//! ```

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::{Color, Error, Key, Rect, RenderedFrame, Session, Style, ThemePalette};

/// The non-text contrast threshold (WCAG 1.4.11) for focus indicators,
/// borders and other graphical cues.
pub const NON_TEXT_RATIO: f64 = 3.0;

/// A WCAG text contrast level.
#[derive(
    Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    /// 4.5:1.
    #[default]
    Aa,
    /// 7:1.
    Aaa,
}

impl Level {
    /// The lowest text ratio this level accepts.
    pub const fn ratio(self) -> f64 {
        match self {
            Self::Aa => 4.5,
            Self::Aaa => 7.0,
        }
    }

    /// Whether a text contrast ratio meets this level.
    pub fn passes(self, ratio: f64) -> bool {
        ratio >= self.ratio()
    }

    /// The level's lowercase name.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Aa => "aa",
            Self::Aaa => "aaa",
        }
    }
}

/// The relative luminance of an 8-bit sRGB colour, from 0 to 1.
pub fn luminance(rgb: [u8; 3]) -> f64 {
    let [red, green, blue] = rgb.map(linear_channel);
    0.2126 * red + 0.7152 * green + 0.0722 * blue
}

fn linear_channel(value: u8) -> f64 {
    let value = f64::from(value) / 255.0;
    if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

/// The WCAG contrast ratio of two 8-bit sRGB colours, from 1 to 21. The
/// order of the arguments does not matter.
pub fn ratio(a: [u8; 3], b: [u8; 3]) -> f64 {
    let (a, b) = (luminance(a), luminance(b));
    let (lighter, darker) = if a >= b { (a, b) } else { (b, a) };
    (lighter + 0.05) / (darker + 0.05)
}

/// The highest text level a ratio meets, or `None` below AA.
pub fn level(ratio: f64) -> Option<Level> {
    if Level::Aaa.passes(ratio) {
        Some(Level::Aaa)
    } else if Level::Aa.passes(ratio) {
        Some(Level::Aa)
    } else {
        None
    }
}

/// Whether a ratio meets the 3:1 non-text threshold.
pub fn passes_non_text(ratio: f64) -> bool {
    ratio >= NON_TEXT_RATIO
}

/// The RGB value of a colour whose appearance does not depend on the
/// terminal: true colour and the fixed xterm cube and gray ramp (indexed
/// 16 to 255). The terminal default, named colours and indexed 0 to 15 come
/// from the terminal's own palette and are unknown.
pub fn known_rgb(color: Color) -> Option<[u8; 3]> {
    match color {
        Color::Rgb(red, green, blue) => Some([red, green, blue]),
        Color::Indexed(16..=255) => color.rgb(),
        _ => None,
    }
}

/// A colour-vision deficiency, simulated at full severity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Deficiency {
    /// Red-blind: no long-wavelength cones.
    Protanopia,
    /// Green-blind: no medium-wavelength cones.
    Deuteranopia,
    /// Blue-blind: no short-wavelength cones.
    Tritanopia,
}

impl Deficiency {
    /// Every simulated deficiency.
    pub const ALL: &[Self] = &[Self::Protanopia, Self::Deuteranopia, Self::Tritanopia];

    /// Machado, Oliveira and Fernandes (2009), severity 1.0, applied to
    /// linear sRGB.
    const fn matrix(self) -> [[f64; 3]; 3] {
        match self {
            Self::Protanopia => [
                [0.152286, 1.052583, -0.204868],
                [0.114503, 0.786281, 0.099216],
                [-0.003882, -0.048116, 1.051998],
            ],
            Self::Deuteranopia => [
                [0.367322, 0.860646, -0.227968],
                [0.280085, 0.672501, 0.047413],
                [-0.011820, 0.042940, 0.968881],
            ],
            Self::Tritanopia => [
                [1.255528, -0.076749, -0.178779],
                [-0.078411, 0.930809, 0.147602],
                [0.004733, 0.691367, 0.303900],
            ],
        }
    }

    /// The deficiency's lowercase name.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Protanopia => "protanopia",
            Self::Deuteranopia => "deuteranopia",
            Self::Tritanopia => "tritanopia",
        }
    }
}

/// The OKLab coordinates of a colour as seen with a deficiency, or with
/// normal vision for `None`.
pub fn oklab(rgb: [u8; 3], deficiency: Option<Deficiency>) -> [f64; 3] {
    let linear = rgb.map(linear_channel);
    let [r, g, b] = match deficiency {
        None => linear,
        Some(deficiency) => deficiency.matrix().map(|row| {
            (row[0] * linear[0] + row[1] * linear[1] + row[2] * linear[2]).clamp(0.0, 1.0)
        }),
    };
    let l = (0.412_221_470_8 * r + 0.536_332_536_3 * g + 0.051_445_992_9 * b).cbrt();
    let m = (0.211_903_498_2 * r + 0.680_699_545_1 * g + 0.107_396_956_6 * b).cbrt();
    let s = (0.088_302_461_9 * r + 0.281_718_837_6 * g + 0.629_978_700_5 * b).cbrt();
    [
        0.210_454_255_3 * l + 0.793_617_785_0 * m - 0.004_072_046_8 * s,
        1.977_998_495_1 * l - 2.428_592_205_0 * m + 0.450_593_709_9 * s,
        0.025_904_037_1 * l + 0.782_771_766_2 * m - 0.808_675_766_0 * s,
    ]
}

/// The Euclidean OKLab distance between two colours as seen with a
/// deficiency, or with normal vision for `None`.
pub fn oklab_distance(a: [u8; 3], b: [u8; 3], deficiency: Option<Deficiency>) -> f64 {
    let (a, b) = (oklab(a, deficiency), oklab(b, deficiency));
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// The smallest OKLab distance a colourblind-safe palette keeps between
/// `success`, `warning` and `error` under every simulated deficiency.
pub const SEVERITY_SEPARATION: f64 = 0.09;

/// The closest pair of severity colours under a simulated deficiency.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Separation {
    /// The OKLab distance.
    pub distance: f64,
    /// The simulated deficiency.
    pub deficiency: Deficiency,
    /// The two severity tokens that are closest.
    pub pair: [&'static str; 2],
}

const TEXT_TOKENS: [&str; 8] = [
    "foreground",
    "primary",
    "secondary",
    "accent",
    "success",
    "warning",
    "error",
    "muted",
];
const FILL_TOKENS: [&str; 3] = ["background", "surface", "panel"];
const SEVERITY_TOKENS: [&str; 3] = ["success", "warning", "error"];

/// One measured foreground and background pair of a palette check.
#[derive(Debug, Clone, PartialEq)]
pub struct ContrastPair {
    /// The text token, or `<style>.foreground` for a widget style.
    pub foreground: String,
    /// The fill token, or `<style>.background` for a widget style.
    pub background: String,
    /// The measured colours, after the session's colour conversion.
    pub foreground_color: Color,
    /// The measured background colour.
    pub background_color: Color,
    /// The ratio, or `None` when a colour comes from the terminal's palette.
    pub ratio: Option<f64>,
    /// Whether the pair meets the level, or `None` when it is unknown.
    pub pass: Option<bool>,
    /// Exempt pairs (the disabled button) are reported but never fail.
    pub exempt: bool,
}

/// The result of a palette check.
#[derive(Debug, Clone, PartialEq)]
pub struct ContrastReport {
    /// The level checked against.
    pub level: Level,
    /// Whether every pair that is not exempt is known and meets the level.
    pub pass: bool,
    /// Every measured pair.
    pub pairs: Vec<ContrastPair>,
    /// The closest severity colours under simulated colour-vision
    /// deficiencies, when all three are known.
    pub separation: Option<Separation>,
}

/// Check a palette's text tokens on its fill tokens, `foreground` on
/// `boost`, and its widget styles, measured as the palette defines them.
pub fn check_palette(palette: &ThemePalette, level: Level) -> ContrastReport {
    check_palette_with(palette, level, |color| color)
}

fn check_palette_with(
    palette: &ThemePalette,
    level: Level,
    convert: impl Fn(Color) -> Color,
) -> ContrastReport {
    let token = |name: &str| convert(palette.tokens.get(name).copied().unwrap_or_default());
    let mut pairs = Vec::new();
    let mut push = |foreground: String, background: String, colors: (Color, Color), exempt| {
        let ratio = known_rgb(colors.0)
            .zip(known_rgb(colors.1))
            .map(|(a, b)| ratio(a, b));
        pairs.push(ContrastPair {
            foreground,
            background,
            foreground_color: colors.0,
            background_color: colors.1,
            ratio,
            pass: ratio.map(|ratio| level.passes(ratio)),
            exempt,
        });
    };
    for background in FILL_TOKENS {
        for foreground in TEXT_TOKENS {
            push(
                foreground.to_owned(),
                background.to_owned(),
                (token(foreground), token(background)),
                false,
            );
        }
    }
    push(
        "foreground".to_owned(),
        "boost".to_owned(),
        (token("foreground"), token("boost")),
        false,
    );
    let styles = palette.styles;
    for (name, style, exempt) in [
        ("text", styles.text, false),
        ("button", styles.button, false),
        ("focused_button", styles.focused_button, false),
        ("disabled_button", styles.disabled_button, true),
    ] {
        push(
            format!("{name}.foreground"),
            format!("{name}.background"),
            (convert(style.foreground), convert(style.background)),
            exempt,
        );
    }
    let pass = pairs
        .iter()
        .all(|pair| pair.exempt || pair.pass == Some(true));
    let severities: Option<Vec<[u8; 3]>> = SEVERITY_TOKENS
        .iter()
        .map(|name| known_rgb(token(name)))
        .collect();
    let separation = severities.map(|colors| severity_separation(&colors));
    ContrastReport {
        level,
        pass,
        pairs,
        separation,
    }
}

fn severity_separation(colors: &[[u8; 3]]) -> Separation {
    let mut closest: Option<Separation> = None;
    for &deficiency in Deficiency::ALL {
        for (a, b) in [(0, 1), (0, 2), (1, 2)] {
            let distance = oklab_distance(colors[a], colors[b], Some(deficiency));
            if closest.is_none_or(|closest| distance < closest.distance) {
                closest = Some(Separation {
                    distance,
                    deficiency,
                    pair: [SEVERITY_TOKENS[a], SEVERITY_TOKENS[b]],
                });
            }
        }
    }
    closest.expect("three severity pairs")
}

/// A run of text in a frame below the audited level, or with a colour the
/// audit cannot know.
#[derive(Debug, Clone, PartialEq)]
pub struct ContrastFinding {
    /// The component that painted the run, or `None` for runtime surfaces
    /// such as notifications.
    pub key: Option<Key>,
    /// The run's cells: one row high.
    pub rect: Rect,
    /// The painted colours, after the session's colour conversion and with
    /// reverse video applied.
    pub foreground: Color,
    /// The painted background colour.
    pub background: Color,
    /// The ratio, or `None` when a colour comes from the terminal's palette.
    pub ratio: Option<f64>,
    /// The run's text.
    pub text: String,
}

/// The result of a frame audit.
#[derive(Debug, Clone, PartialEq)]
pub struct ContrastAudit {
    /// The level audited against.
    pub level: Level,
    /// Runs whose known ratio is below the level.
    pub findings: Vec<ContrastFinding>,
    /// Runs whose foreground or background comes from the terminal's
    /// palette. Text in the terminal's own default colours is not listed.
    pub unknown: Vec<ContrastFinding>,
}

/// Audit the painted text of a frame. `skip` reports components whose text
/// is exempt, such as disabled controls.
pub(crate) fn audit_frame(
    frame: &RenderedFrame,
    level: Level,
    mut skip: impl FnMut(Key) -> bool,
) -> ContrastAudit {
    let size = frame.size();
    let geometry = frame.geometry();
    let mut skipped: HashMap<Key, bool> = HashMap::new();
    let owner = |column: u16, row: u16| -> Option<Key> {
        if frame.notification_at(column, row).is_some() {
            return None;
        }
        let (x, y) = (i32::from(column), i32::from(row));
        geometry
            .iter()
            .rev()
            .find(|entry| entry.clip.contains(x, y))
            .map(|entry| entry.key)
    };
    let mut audit = ContrastAudit {
        level,
        findings: Vec::new(),
        unknown: Vec::new(),
    };
    struct Run {
        key: Option<Key>,
        colors: (Color, Color),
        start: u16,
        end: u16,
        text: String,
    }
    let finish = |run: Option<Run>, row: u16, audit: &mut ContrastAudit| {
        let Some(run) = run else { return };
        let text = run.text.trim_end().to_owned();
        if text.trim().is_empty() {
            return;
        }
        let (foreground, background) = run.colors;
        let ratio = known_rgb(foreground)
            .zip(known_rgb(background))
            .map(|(a, b)| ratio(a, b));
        let finding = ContrastFinding {
            key: run.key,
            rect: Rect::new(i32::from(run.start), i32::from(row), run.end - run.start, 1),
            foreground,
            background,
            ratio: ratio.map(round),
            text,
        };
        match ratio {
            Some(ratio) if !level.passes(ratio) => audit.findings.push(finding),
            Some(_) => {}
            None if foreground == Color::Default && background == Color::Default => {}
            None => audit.unknown.push(finding),
        }
    };
    for row in 0..size.rows {
        let mut run: Option<Run> = None;
        for column in 0..size.columns {
            let Some(cell) = frame.cell(column, row) else {
                continue;
            };
            if cell.width() == 0 {
                continue;
            }
            let attributes = frame.text_attributes(column, row).unwrap_or_default();
            let Style {
                mut foreground,
                mut background,
                ..
            } = cell.style();
            if attributes.reverse {
                std::mem::swap(&mut foreground, &mut background);
            }
            let key = owner(column, row);
            let exempt = attributes.hidden
                || attributes.dim
                || key.is_some_and(|key| *skipped.entry(key).or_insert_with(|| skip(key)));
            let blank = cell.symbol().trim().is_empty();
            if exempt {
                finish(run.take(), row, &mut audit);
                continue;
            }
            let colors = (foreground, background);
            match &mut run {
                Some(current) if current.key == key && (current.colors == colors || blank) => {
                    current.text.push_str(cell.symbol());
                    current.end = column + cell.width();
                }
                _ if blank => {
                    // Spaces end a run of other colours but start none.
                    finish(run.take(), row, &mut audit);
                }
                _ => {
                    finish(run.take(), row, &mut audit);
                    run = Some(Run {
                        key,
                        colors,
                        start: column,
                        end: column + cell.width(),
                        text: cell.symbol().to_owned(),
                    });
                }
            }
        }
        finish(run.take(), row, &mut audit);
    }
    for finding in audit.findings.iter_mut().chain(audit.unknown.iter_mut()) {
        let trimmed = crate::render::text_columns(&finding.text);
        finding.rect.width = trimmed.min(finding.rect.width);
    }
    audit
}

/// Round a ratio to two decimals for reports.
fn round(ratio: f64) -> f64 {
    (ratio * 100.0).round() / 100.0
}

impl Session {
    /// Check a registered or built-in palette at a level. Colours are
    /// measured after this session's palette handling and colour depth, so
    /// an indexed session checks the quantized colours; colours that come
    /// from the terminal's own palette are reported as unknown.
    pub fn theme_contrast(&self, name: &str, level: Level) -> Result<ContrastReport, Error> {
        self.ensure_open()?;
        let palette = self.palette_named(name).ok_or(Error::InvalidTheme)?;
        let mut report = check_palette_with(&palette, level, |color| self.styles.project(color));
        for pair in &mut report.pairs {
            pair.ratio = pair.ratio.map(round);
        }
        Ok(report)
    }

    /// Audit the arranged frame for runs of text below a level. Hidden, dim
    /// and disabled text is skipped, and text in colours from the terminal's
    /// palette is listed as unknown.
    pub fn contrast_audit(&mut self, level: Level) -> Result<ContrastAudit, Error> {
        self.ensure_open()?;
        self.refresh_stylesheet();
        self.refresh_frame()?;
        let frame = self.frame.as_ref().expect("frame refreshed");
        Ok(audit_frame(frame, level, |key| self.disabled_text(key)))
    }

    /// Whether a component or one of its ancestors is disabled.
    pub(crate) fn disabled_text(&self, key: Key) -> bool {
        fn walk(node: &crate::Node, key: Key, disabled: bool) -> Option<bool> {
            let disabled = disabled || node.disabled_for_style();
            if node.key == key {
                return Some(disabled);
            }
            let mut found = None;
            node.visit_children(|child| {
                if found.is_none() {
                    found = walk(child, key, disabled);
                }
            });
            found
        }
        self.root
            .as_ref()
            .and_then(|root| walk(root, key, false))
            .unwrap_or(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ThemeAppearance;

    #[test]
    fn known_ratios() {
        let white = [255, 255, 255];
        assert_eq!(ratio([0, 0, 0], white), 21.0);
        assert_eq!(ratio(white, [0, 0, 0]), 21.0);
        assert_eq!(round(ratio([0x77, 0x77, 0x77], white)), 4.48);
        assert_eq!(ratio(white, white), 1.0);
        assert_eq!(level(ratio([0x77, 0x77, 0x77], white)), None);
        assert_eq!(level(ratio([0x76, 0x76, 0x76], white)), Some(Level::Aa));
        assert_eq!(level(ratio([0x59, 0x59, 0x59], white)), Some(Level::Aaa));
        // #959595 on white is about 3.0:1, the non-text threshold.
        assert!(passes_non_text(ratio([0x94, 0x94, 0x94], white)));
        assert!(!passes_non_text(ratio([0x96, 0x96, 0x96], white)));
    }

    #[test]
    fn luminance_uses_the_srgb_threshold() {
        assert_eq!(luminance([0, 0, 0]), 0.0);
        assert_eq!(luminance([255, 255, 255]), 1.0);
        // 10/255 is below 0.04045 and takes the linear segment.
        assert!((luminance([10, 10, 10]) - 10.0 / 255.0 / 12.92).abs() < 1e-12);
        assert!((luminance([255, 0, 0]) - 0.2126).abs() < 1e-12);
    }

    #[test]
    fn terminal_palette_colors_are_unknown() {
        assert_eq!(known_rgb(Color::Default), None);
        assert_eq!(known_rgb(Color::BrightWhite), None);
        assert_eq!(known_rgb(Color::Indexed(9)), None);
        assert_eq!(known_rgb(Color::Indexed(16)), Some([0, 0, 0]));
        assert_eq!(known_rgb(Color::Indexed(231)), Some([255, 255, 255]));
        assert_eq!(known_rgb(Color::Indexed(232)), Some([8, 8, 8]));
    }

    #[test]
    fn the_light_palette_fails_on_panel() {
        let report = check_palette(&ThemePalette::built_in(ThemeAppearance::Light), Level::Aa);
        assert!(!report.pass);
        let failing: Vec<_> = report
            .pairs
            .iter()
            .filter(|pair| !pair.exempt && pair.pass == Some(false))
            .map(|pair| (pair.foreground.as_str(), pair.background.as_str()))
            .collect();
        assert_eq!(
            failing,
            [
                ("accent", "panel"),
                ("muted", "panel"),
                ("focused_button.foreground", "focused_button.background"),
            ]
        );
    }

    #[test]
    fn the_dark_palette_merges_severity_colors_under_deuteranopia() {
        let report = check_palette(&ThemePalette::built_in(ThemeAppearance::Dark), Level::Aa);
        assert!(report.pass);
        let separation = report.separation.unwrap();
        assert!(separation.distance < SEVERITY_SEPARATION, "{separation:?}");
        assert_eq!(separation.deficiency, Deficiency::Deuteranopia);
        assert_eq!(separation.pair, ["success", "error"]);
    }

    #[test]
    fn high_contrast_palettes_meet_aaa() {
        for (appearance, lowest) in [
            (ThemeAppearance::Dark, 9.46),
            (ThemeAppearance::Light, 7.47),
        ] {
            let report = check_palette(&ThemePalette::high_contrast(appearance), Level::Aaa);
            assert!(report.pass, "{appearance:?}: {report:#?}");
            let minimum = report
                .pairs
                .iter()
                .filter(|pair| !pair.foreground.contains('.'))
                .filter_map(|pair| pair.ratio)
                .fold(f64::INFINITY, f64::min);
            assert_eq!(round(minimum), lowest, "{appearance:?}");
        }
    }

    #[test]
    fn colorblind_palettes_meet_aa_and_keep_severities_apart() {
        for (appearance, lowest, separation) in [
            (ThemeAppearance::Dark, 5.57, 0.094),
            (ThemeAppearance::Light, 5.05, 0.099),
        ] {
            let palette = ThemePalette::colorblind(appearance);
            let report = check_palette(&palette, Level::Aa);
            assert!(report.pass, "{appearance:?}: {report:#?}");
            let minimum = report
                .pairs
                .iter()
                .filter(|pair| !pair.foreground.contains('.'))
                .filter_map(|pair| pair.ratio)
                .fold(f64::INFINITY, f64::min);
            assert_eq!(round(minimum), lowest, "{appearance:?}");
            let closest = report.separation.unwrap();
            assert!(closest.distance >= SEVERITY_SEPARATION, "{closest:?}");
            assert_eq!((closest.distance * 1000.0).round() / 1000.0, separation);
            // Every pair under every deficiency, not only the closest.
            let rgb = |name: &str| known_rgb(palette.tokens[name]).unwrap();
            for &deficiency in Deficiency::ALL {
                for (a, b) in [
                    ("success", "warning"),
                    ("success", "error"),
                    ("warning", "error"),
                ] {
                    let distance = oklab_distance(rgb(a), rgb(b), Some(deficiency));
                    assert!(
                        distance >= SEVERITY_SEPARATION,
                        "{appearance:?} {deficiency:?} {a} {b}"
                    );
                }
            }
        }
    }

    #[test]
    fn oklab_matches_reference_values() {
        // Reference values from Björn Ottosson's OKLab definition.
        let white = oklab([255, 255, 255], None);
        assert!((white[0] - 1.0).abs() < 1e-3 && white[1].abs() < 1e-3 && white[2].abs() < 1e-3);
        let red = oklab([255, 0, 0], None);
        assert!((red[0] - 0.628).abs() < 1e-3, "{red:?}");
        assert!((red[1] - 0.225).abs() < 1e-3, "{red:?}");
        assert!((red[2] - 0.126).abs() < 1e-3, "{red:?}");
        // Gray stays gray under every simulation.
        for &deficiency in Deficiency::ALL {
            assert!(oklab_distance([128, 128, 128], [128, 128, 128], Some(deficiency)) < 1e-9);
            let gray = oklab([128, 128, 128], Some(deficiency));
            assert!(
                gray[1].abs() < 2e-3 && gray[2].abs() < 2e-3,
                "{deficiency:?} {gray:?}"
            );
        }
    }
}
