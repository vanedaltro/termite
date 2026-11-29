//! Gregorian month views with stable calendar navigation.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{
    AttributedRichText, AttributedTextSpan, Color, KeySymbol, RichText, TextAlign,
    TextAttributeOverrides, TextOverflow, TextSpan, TextStyle,
};

pub const CALENDAR_ROWS: u16 = 8;
pub(crate) const CALENDAR_COLUMNS: u16 = 7 * 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CalendarDate {
    pub year: u16,
    pub month: u8,
    pub day: u8,
}

impl CalendarDate {
    pub fn valid(self) -> bool {
        (1..=9999).contains(&self.year) && (1..=days(self.year, self.month)).contains(&self.day)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Calendar {
    date: CalendarDate,
    featured: BTreeSet<CalendarDate>,
    events: BTreeMap<CalendarDate, CalendarEventStyle>,
}

/// Presentation overrides for a date in a calendar.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CalendarEventStyle {
    pub style: TextStyle,
    pub attributes: TextAttributeOverrides,
}

impl Calendar {
    pub fn new(
        date: CalendarDate,
        featured: impl IntoIterator<Item = CalendarDate>,
    ) -> Option<Self> {
        let featured: BTreeSet<_> = featured.into_iter().collect();
        (date.valid() && featured.iter().all(|date| date.valid())).then_some(Self {
            date,
            featured,
            events: BTreeMap::new(),
        })
    }

    pub fn date(&self) -> CalendarDate {
        self.date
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
        let week = y.checked_sub(2)?;
        if x >= 21 || week >= 6 {
            return None;
        }
        let slot = week * 7 + x / 3;
        let day = slot.checked_sub(u16::from(first_weekday(self.date)))? + 1;
        if day > u16::from(days(self.date.year, self.date.month)) {
            return None;
        }
        self.date.day = day as u8;
        Some(self.date)
    }

    fn shift_month(&mut self, offset: i32) {
        let month = i32::from(self.date.year - 1) * 12 + i32::from(self.date.month - 1);
        let shifted = month + offset;
        if !(0..9999 * 12).contains(&shifted) {
            return;
        }
        self.date.year = (shifted / 12 + 1) as u16;
        self.date.month = (shifted % 12 + 1) as u8;
        self.date.day = self.date.day.min(days(self.date.year, self.date.month));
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

    pub fn display(&self, focused: bool) -> RichText {
        self.display_attributed(focused).into_text()
    }

    pub fn display_attributed(&self, focused: bool) -> AttributedRichText {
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
        let style = TextStyle {
            bold: Some(true),
            ..TextStyle::default()
        };
        let mut spans = vec![
            TextSpan::plain(format!(
                "{} {}",
                MONTHS[usize::from(self.date.month) - 1],
                self.date.year
            ))
            .styled(style)
            .into(),
            TextSpan::plain("\nSu Mo Tu We Th Fr Sa")
                .styled(style)
                .into(),
        ];
        let start = i16::from(first_weekday(self.date));
        let last = i16::from(days(self.date.year, self.date.month));
        for slot in 0..42 {
            if slot % 7 == 0 {
                spans.push(TextSpan::plain("\n").into());
            }
            let day = slot - start + 1;
            if !(1..=last).contains(&day) {
                spans.push(TextSpan::plain("   ").into());
                continue;
            }
            let date = CalendarDate {
                day: day as u8,
                ..self.date
            };
            let selected = date == self.date;
            let featured = self.featured.contains(&date);
            let event = self.events.get(&date).copied().unwrap_or_default();
            let style = TextStyle {
                foreground: event
                    .style
                    .foreground
                    .or((featured || selected).then_some(Color::Cyan)),
                background: (focused && selected)
                    .then_some(Color::Indexed(4))
                    .or(event.style.background),
                bold: event.style.bold.or((featured || selected).then_some(true)),
            };
            spans.push(AttributedTextSpan {
                span: TextSpan::plain(format!("{day:>2}")).styled(style),
                attributes: event.attributes,
            });
            spans.push(TextSpan::plain(" ").into());
        }
        AttributedRichText::new(spans)
            .with_flow(TextAlign::Start, TextOverflow::Clip)
            .with_viewport(0, 0, Some(CALENDAR_ROWS))
    }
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
