//! Gregorian month views with stable calendar navigation.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{
    AttributedRichText, AttributedTextSpan, Color, KeySymbol, RichText, TextAlign,
    TextAttributeOverrides, TextOverflow, TextSpan, TextStyle,
};

/// The rows a calendar needs: a month header, a weekday header and six weeks.
pub const CALENDAR_ROWS: u16 = 8;
pub(crate) const CALENDAR_COLUMNS: u16 = 7 * 3;

/// A date in the proleptic Gregorian calendar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CalendarDate {
    /// The year, from 1 to 9999.
    pub year: u16,
    /// The month, from 1 to 12.
    pub month: u8,
    /// The day of the month, from 1.
    pub day: u8,
}

impl CalendarDate {
    /// Whether the date exists.
    pub fn valid(self) -> bool {
        (1..=9999).contains(&self.year) && (1..=days(self.year, self.month)).contains(&self.day)
    }
}

/// A month calendar with a selected date and featured dates.
///
/// ```
/// use termite::{Calendar, CalendarDate, Node, Widget};
///
/// let today = CalendarDate { year: 2026, month: 3, day: 14 };
/// let calendar = Calendar::new(today, []).expect("valid date");
/// assert_eq!(calendar.date(), today);
/// let node = Node::widget(1, Widget::Calendar(calendar));
/// # let _ = node;
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Calendar {
    date: CalendarDate,
    featured: BTreeSet<CalendarDate>,
    events: BTreeMap<CalendarDate, CalendarEventStyle>,
    presentation: CalendarPresentation,
}

/// Presentation overrides for a date in a calendar.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CalendarEventStyle {
    /// Colors and weight.
    pub style: TextStyle,
    /// Inline attributes.
    pub attributes: TextAttributeOverrides,
}

impl CalendarEventStyle {
    fn overlay(self, next: Self) -> Self {
        let base = self.attributes;
        let extra = next.attributes;
        Self {
            style: TextStyle {
                foreground: next.style.foreground.or(self.style.foreground),
                background: next.style.background.or(self.style.background),
                bold: next.style.bold.or(self.style.bold),
            },
            attributes: TextAttributeOverrides {
                dim: extra.dim.or(base.dim),
                italic: extra.italic.or(base.italic),
                overline: extra.overline.or(base.overline),
                underline: extra.underline.or(base.underline),
                underline_color: extra.underline_color.or(base.underline_color),
                blink: extra.blink.or(base.blink),
                reverse: extra.reverse.or(base.reverse),
                hidden: extra.hidden.or(base.hidden),
                strike: extra.strike.or(base.strike),
            },
        }
    }

    fn span(self, text: impl Into<String>) -> AttributedTextSpan {
        AttributedTextSpan {
            span: TextSpan::plain(text).styled(self.style),
            attributes: self.attributes,
        }
    }
}

/// Optional headings, adjacent-month dates, and styles for a month view.
///
/// New fields may be added in a minor release, so build it with its
/// constructor or `Default` and the setters rather than a struct literal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct CalendarPresentation {
    /// The month header's style, or `None` to hide the header.
    pub month_header: Option<CalendarEventStyle>,
    /// The weekday header's style, or `None` to hide the header.
    pub weekday_header: Option<CalendarEventStyle>,
    /// The style of adjacent-month dates, or `None` to hide them.
    pub surrounding: Option<CalendarEventStyle>,
    /// The style of the month's dates.
    pub day_style: CalendarEventStyle,
    /// Size the month grid to the weeks intersecting the displayed month.
    pub compact: bool,
}

impl Default for CalendarPresentation {
    fn default() -> Self {
        let header = Some(CalendarEventStyle {
            style: TextStyle {
                bold: Some(true),
                ..TextStyle::default()
            },
            ..CalendarEventStyle::default()
        });
        Self {
            month_header: header,
            weekday_header: header,
            surrounding: None,
            day_style: CalendarEventStyle::default(),
            compact: false,
        }
    }
}

impl CalendarPresentation {
    /// Bold month and weekday headers, hidden adjacent-month dates and a
    /// six-week grid, the same as `Default`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Style the month header, or hide it with `None`.
    pub fn with_month_header(mut self, style: Option<CalendarEventStyle>) -> Self {
        self.month_header = style;
        self
    }

    /// Style the weekday header, or hide it with `None`.
    pub fn with_weekday_header(mut self, style: Option<CalendarEventStyle>) -> Self {
        self.weekday_header = style;
        self
    }

    /// Show adjacent-month dates in `style`, or hide them with `None`.
    pub fn with_surrounding(mut self, style: Option<CalendarEventStyle>) -> Self {
        self.surrounding = style;
        self
    }

    /// Set the style of the month's dates.
    pub fn with_day_style(mut self, style: CalendarEventStyle) -> Self {
        self.day_style = style;
        self
    }

    /// Size the grid to the weeks of the displayed month, or not.
    pub fn with_compact(mut self, compact: bool) -> Self {
        self.compact = compact;
        self
    }
}

impl Calendar {
    /// A calendar on `date` that features `featured`, or `None` when a date does not exist.
    pub fn new(
        date: CalendarDate,
        featured: impl IntoIterator<Item = CalendarDate>,
    ) -> Option<Self> {
        let featured: BTreeSet<_> = featured.into_iter().collect();
        (date.valid() && featured.iter().all(|date| date.valid())).then_some(Self {
            date,
            featured,
            events: BTreeMap::new(),
            presentation: CalendarPresentation::default(),
        })
    }

    /// The selected date.
    pub fn date(&self) -> CalendarDate {
        self.date
    }

    /// Set the headings, adjacent-month dates and styles.
    pub fn with_presentation(mut self, presentation: CalendarPresentation) -> Self {
        self.presentation = presentation;
        self
    }

    fn header_rows(&self) -> u16 {
        u16::from(self.presentation.month_header.is_some())
            + u16::from(self.presentation.weekday_header.is_some())
    }

    fn month_weeks(&self) -> u16 {
        u16::from(first_weekday(self.date) + days(self.date.year, self.date.month)).div_ceil(7)
    }

    pub(crate) fn rows(&self) -> u16 {
        let weeks = if self.presentation.compact {
            self.month_weeks()
        } else {
            CALENDAR_ROWS - 2
        };
        self.header_rows() + weeks
    }

    /// Replace event styles. Later entries for the same date take precedence.
    pub fn with_event_styles(
        mut self,
        events: impl IntoIterator<Item = (CalendarDate, CalendarEventStyle)>,
    ) -> Option<Self> {
        self.events = events.into_iter().collect();
        self.events.keys().all(|date| date.valid()).then_some(self)
    }

    pub(crate) fn retain(&mut self, previous: &Self) {
        self.date = previous.date;
    }

    pub(crate) fn key(&mut self, key: &KeySymbol) -> Option<(CalendarDate, bool)> {
        match key {
            KeySymbol::Left => self.shift_days(-1),
            KeySymbol::Right => self.shift_days(1),
            KeySymbol::Up => self.shift_days(-7),
            KeySymbol::Down => self.shift_days(7),
            KeySymbol::PageUp => self.shift_month(-1),
            KeySymbol::PageDown => self.shift_month(1),
            KeySymbol::Home => self.date.day = 1,
            KeySymbol::End => self.date.day = days(self.date.year, self.date.month),
            KeySymbol::Enter => return Some((self.date, true)),
            _ => return None,
        }
        Some((self.date, false))
    }

    pub(crate) fn click(&mut self, x: u16, y: u16) -> Option<CalendarDate> {
        let week = y.checked_sub(self.header_rows())?;
        if x >= CALENDAR_COLUMNS || y >= self.rows() {
            return None;
        }
        self.date = self.date_for_slot(week * 7 + x / 3)?;
        Some(self.date)
    }

    fn date_for_slot(&self, slot: u16) -> Option<CalendarDate> {
        let day = slot as i16 - i16::from(first_weekday(self.date)) + 1;
        let last = i16::from(days(self.date.year, self.date.month));
        if (1..=last).contains(&day) {
            return Some(CalendarDate {
                day: day as u8,
                ..self.date
            });
        }
        self.presentation.surrounding?;
        if slot / 7 >= self.month_weeks() {
            return None;
        }
        let mut adjacent = self.date;
        let offset = if day < 1 { -1 } else { 1 };
        if !shift_month(&mut adjacent, offset) {
            return None;
        }
        adjacent.day = if day < 1 {
            (i16::from(days(adjacent.year, adjacent.month)) + day) as u8
        } else {
            (day - last) as u8
        };
        Some(adjacent)
    }

    fn shift_month(&mut self, offset: i32) {
        shift_month(&mut self.date, offset);
    }

    fn shift_days(&mut self, delta: i8) {
        for _ in 0..delta.unsigned_abs() {
            let before = self.date;
            match delta.is_positive() {
                true if self.date.day < days(self.date.year, self.date.month) => self.date.day += 1,
                true => {
                    self.shift_month(1);
                    if self.date == before {
                        break;
                    }
                    self.date.day = 1;
                }
                false if self.date.day > 1 => self.date.day -= 1,
                false => {
                    self.shift_month(-1);
                    if self.date == before {
                        break;
                    }
                    self.date.day = days(self.date.year, self.date.month);
                }
            }
        }
    }

    /// Draw the month as plain styled text.
    pub fn display(&self, focused: bool) -> RichText {
        self.display_attributed(focused).into_text()
    }

    /// Draw the month as attributed text.
    pub fn display_attributed(&self, focused: bool) -> AttributedRichText {
        self.display_with_color(focused, false)
    }

    /// The display, with reverse video on the focused date when the frame
    /// has no colour, since the focus background would be lost.
    pub(crate) fn display_with_color(&self, focused: bool, no_color: bool) -> AttributedRichText {
        const MONTHS: [&str; 12] = [
            "January",
            "February",
            "March",
            "April",
            "May",
            "June",
            "July",
            "August",
            "September",
            "October",
            "November",
            "December",
        ];
        let mut spans = Vec::new();
        if let Some(header) = self.presentation.month_header {
            spans.push(header.span(format!(
                "{} {}",
                MONTHS[usize::from(self.date.month) - 1],
                self.date.year
            )));
        }
        if let Some(header) = self.presentation.weekday_header {
            if !spans.is_empty() {
                spans.push(TextSpan::plain("\n").into());
            }
            spans.push(header.span("Su Mo Tu We Th Fr Sa"));
        }
        let gutter = CalendarEventStyle {
            style: TextStyle {
                background: self.presentation.day_style.style.background,
                ..TextStyle::default()
            },
            ..CalendarEventStyle::default()
        };
        for slot in 0..(self.rows() - self.header_rows()) * 7 {
            if slot % 7 == 0 && !spans.is_empty() {
                spans.push(TextSpan::plain("\n").into());
            }
            let Some(date) = self.date_for_slot(slot) else {
                spans.push(gutter.span("   "));
                continue;
            };
            let selected = date == self.date;
            let highlighted = selected || self.featured.contains(&date);
            let mut style = self.presentation.day_style;
            if date.month != self.date.month {
                style = style.overlay(self.presentation.surrounding.unwrap_or_default());
            }
            let event = self.events.get(&date).copied().unwrap_or_default();
            if highlighted {
                style.style.foreground = Some(Color::Cyan);
                style.style.bold = Some(true);
            }
            style = style.overlay(event);
            if focused && selected {
                style.style.background = Some(Color::Indexed(4));
            }
            let mut day = style.span(format!("{:>2}", date.day));
            if no_color && focused && selected {
                day.attributes.reverse = Some(true);
            }
            spans.push(day);
            spans.push(gutter.span(" "));
        }
        AttributedRichText::new(spans)
            .with_flow(TextAlign::Start, TextOverflow::Clip)
            .with_viewport(0, 0, Some(self.rows()))
    }
}

fn shift_month(date: &mut CalendarDate, offset: i32) -> bool {
    let month = i32::from(date.year - 1) * 12 + i32::from(date.month - 1) + offset;
    if !(0..9999 * 12).contains(&month) {
        return false;
    }
    date.year = (month / 12 + 1) as u16;
    date.month = (month % 12 + 1) as u8;
    date.day = date.day.min(days(date.year, date.month));
    true
}

fn days(year: u16, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400)) => {
            29
        }
        2 => 28,
        _ => 0,
    }
}

fn first_weekday(date: CalendarDate) -> u8 {
    // January 1, year 1 is Monday in the proleptic Gregorian calendar.
    let year = u32::from(date.year - 1);
    let prior_years = 365 * year + year / 4 - year / 100 + year / 400;
    let prior_months: u32 = (1..date.month)
        .map(|month| u32::from(days(date.year, month)))
        .sum();
    ((prior_years + prior_months + 1) % 7) as u8
}
