//! Wall-time values and `strftime`-style clock formatting without platform time services.
//!
//! Formatting uses a fixed English (POSIX "C") locale so that textual fields are
//! deterministic on every host.

use alloc::{
    borrow::Cow,
    format,
    string::{String, ToString},
    vec::Vec,
};
use core::fmt::Write as _;

const SECONDS_PER_DAY: i64 = 86_400;
/// 0001-01-01T00:00:00 local time, in seconds from the Unix epoch.
const MIN_LOCAL: i64 = -62_135_596_800;
/// 9999-12-31T23:59:59 local time, in seconds from the Unix epoch.
const MAX_LOCAL: i64 = 253_402_300_799;
/// The largest accepted UTC offset magnitude, `23:59`.
const MAX_OFFSET: i32 = 23 * 3600 + 59 * 60;

/// A wall-clock instant with its UTC offset and an optional zone abbreviation.
///
/// The local date stays within years 1 through 9999.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct WallTime {
    unix_seconds: i64,
    offset_seconds: i32,
    zone: Option<String>,
}

/// Why a wall-time value was rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum WallTimeError {
    /// The text is not `YYYY-MM-DDTHH:MM:SS±HH:MM`.
    Malformed,
    /// A field, the offset, or the resulting local date is out of range.
    OutOfRange,
    /// The zone abbreviation is empty or contains control characters.
    InvalidZone,
}

impl core::fmt::Display for WallTimeError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter.write_str(match self {
            Self::Malformed => "wall time must use YYYY-MM-DDTHH:MM:SS±HH:MM",
            Self::OutOfRange => "wall time is out of range",
            Self::InvalidZone => "zone abbreviation must be non-empty text without controls",
        })
    }
}

impl core::error::Error for WallTimeError {}

impl WallTime {
    /// The Unix epoch in UTC.
    pub const EPOCH: Self = Self {
        unix_seconds: 0,
        offset_seconds: 0,
        zone: None,
    };

    /// Build a wall time from Unix seconds and a UTC offset of at most 23:59.
    pub fn new(unix_seconds: i64, offset_seconds: i32) -> Result<Self, WallTimeError> {
        if offset_seconds.unsigned_abs() > MAX_OFFSET as u32 {
            return Err(WallTimeError::OutOfRange);
        }
        let local = unix_seconds
            .checked_add(i64::from(offset_seconds))
            .ok_or(WallTimeError::OutOfRange)?;
        if !(MIN_LOCAL..=MAX_LOCAL).contains(&local) {
            return Err(WallTimeError::OutOfRange);
        }
        Ok(Self {
            unix_seconds,
            offset_seconds,
            zone: None,
        })
    }

    /// Attach the zone abbreviation that `%Z` displays.
    pub fn with_zone(mut self, zone: impl Into<String>) -> Result<Self, WallTimeError> {
        let zone = zone.into();
        if zone.trim().is_empty() || zone.chars().any(char::is_control) {
            return Err(WallTimeError::InvalidZone);
        }
        self.zone = Some(zone);
        Ok(self)
    }

    /// Parse an RFC 3339 date and time with whole seconds and a numeric offset,
    /// such as `2024-12-31T23:59:59+01:00`.
    pub fn parse(text: &str) -> Result<Self, WallTimeError> {
        let bytes = text.as_bytes();
        if bytes.len() != 25
            || bytes[4] != b'-'
            || bytes[7] != b'-'
            || !matches!(bytes[10], b'T' | b't')
            || bytes[13] != b':'
            || bytes[16] != b':'
            || !matches!(bytes[19], b'+' | b'-')
            || bytes[22] != b':'
        {
            return Err(WallTimeError::Malformed);
        }
        let number = |range: core::ops::Range<usize>| -> Result<i64, WallTimeError> {
            bytes[range].iter().try_fold(0i64, |value, byte| {
                byte.is_ascii_digit()
                    .then(|| value * 10 + i64::from(byte - b'0'))
                    .ok_or(WallTimeError::Malformed)
            })
        };
        let (year, month, day) = (number(0..4)?, number(5..7)?, number(8..10)?);
        let (hour, minute, second) = (number(11..13)?, number(14..16)?, number(17..19)?);
        let (offset_hours, offset_minutes) = (number(20..22)?, number(23..25)?);
        if year < 1
            || !(1..=12).contains(&month)
            || day < 1
            || day > days_in_month(year, month)
            || hour > 23
            || minute > 59
            || second > 59
            || offset_hours > 23
            || offset_minutes > 59
        {
            return Err(WallTimeError::OutOfRange);
        }
        let sign = if bytes[19] == b'-' { -1 } else { 1 };
        let offset = sign * (offset_hours * 3600 + offset_minutes * 60);
        let local = days_from_civil(year, month, day) * SECONDS_PER_DAY
            + hour * 3600
            + minute * 60
            + second;
        Self::new(local - offset, offset as i32)
    }

    /// Seconds since the Unix epoch.
    pub fn unix_seconds(&self) -> i64 {
        self.unix_seconds
    }

    /// The UTC offset in seconds east of UTC.
    pub fn offset_seconds(&self) -> i32 {
        self.offset_seconds
    }

    /// The supplied zone abbreviation, or one derived from the offset:
    /// `UTC` for zero and otherwise `UTC±HH:MM`.
    pub fn zone(&self) -> Cow<'_, str> {
        match &self.zone {
            Some(zone) => Cow::Borrowed(zone),
            None if self.offset_seconds == 0 => Cow::Borrowed("UTC"),
            None => Cow::Owned(format!("UTC{}", offset_text(self.offset_seconds, true))),
        }
    }

    /// Move this instant by whole seconds, keeping the offset and zone.
    /// Results beyond the supported date range saturate at its limits.
    pub fn saturating_add_seconds(&self, seconds: i64) -> Self {
        let offset = i64::from(self.offset_seconds);
        let local = self
            .local_seconds()
            .saturating_add(seconds)
            .clamp(MIN_LOCAL, MAX_LOCAL);
        Self {
            unix_seconds: local - offset,
            ..self.clone()
        }
    }

    /// Format as `YYYY-MM-DDTHH:MM:SS±HH:MM`.
    pub fn to_rfc3339(&self) -> String {
        let fields = Fields::of(self);
        format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}{}",
            fields.year,
            fields.month,
            fields.day,
            fields.hour,
            fields.minute,
            fields.second,
            offset_text(self.offset_seconds, true)
        )
    }

    fn local_seconds(&self) -> i64 {
        self.unix_seconds + i64::from(self.offset_seconds)
    }
}

/// Why a clock format was rejected.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ClockFormatError {
    /// The directive after `%` at this byte index is not supported.
    Unsupported {
        /// The byte index of the directive.
        index: usize,
        /// The unsupported directive.
        directive: char,
    },
    /// The format ends with a lone `%`.
    Incomplete,
    /// The format contains a control character, which a one-line clock cannot display.
    ControlCharacter {
        /// The byte index of the control character.
        index: usize,
    },
}

impl core::fmt::Display for ClockFormatError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Unsupported { index, directive } => {
                write!(
                    formatter,
                    "unsupported clock directive %{directive} at byte {index}"
                )
            }
            Self::Incomplete => formatter.write_str("clock format ends with a lone %"),
            Self::ControlCharacter { index } => {
                write!(
                    formatter,
                    "clock format has a control character at byte {index}"
                )
            }
        }
    }
}

impl core::error::Error for ClockFormatError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Field {
    WeekdayShort,
    WeekdayLong,
    MonthShort,
    MonthLong,
    Century,
    Day,
    DaySpace,
    IsoYear,
    IsoYearShort,
    Hour,
    HourSpace,
    Hour12,
    Hour12Space,
    DayOfYear,
    Month,
    Minute,
    Meridiem,
    Second,
    WeekdayMonday,
    WeekSunday,
    IsoWeek,
    WeekdaySunday,
    WeekMonday,
    YearShort,
    Year,
    Offset,
    Zone,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Item {
    Literal(String),
    Field(Field),
}

/// A validated `strftime`-style clock format.
///
/// Supported directives: `%a %A %b %h %B %c %C %d %D %e %F %g %G %H %I %j %k %l
/// %m %M %p %r %R %S %T %u %U %V %w %W %x %X %y %Y %z %Z %%`. Composite
/// directives expand as `%c` = `%a %b %e %H:%M:%S %Y`, `%D` and `%x` =
/// `%m/%d/%y`, `%F` = `%Y-%m-%d`, `%r` = `%I:%M:%S %p`, `%R` = `%H:%M`, and
/// `%T` and `%X` = `%H:%M:%S`. Names use English, `%p` is `AM` or `PM`, `%z`
/// is `±HHMM`, and `%Z` is the zone abbreviation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClockFormat {
    source: String,
    items: Vec<Item>,
}

impl Default for ClockFormat {
    /// The locale time representation, `%X`.
    fn default() -> Self {
        Self::parse("%X").expect("default clock format")
    }
}

impl ClockFormat {
    /// Validate a format such as `%H:%M`.
    pub fn parse(source: &str) -> Result<Self, ClockFormatError> {
        let mut items = Vec::new();
        let mut literal = String::new();
        let mut chars = source.char_indices();
        while let Some((index, ch)) = chars.next() {
            if ch.is_control() {
                return Err(ClockFormatError::ControlCharacter { index });
            }
            if ch != '%' {
                literal.push(ch);
                continue;
            }
            let Some((_, directive)) = chars.next() else {
                return Err(ClockFormatError::Incomplete);
            };
            let expansion: &[Field] = match directive {
                '%' => {
                    literal.push('%');
                    continue;
                }
                'c' => {
                    use Field::*;
                    push_composite(
                        &mut items,
                        &mut literal,
                        &[
                            Some(WeekdayShort),
                            None,
                            Some(MonthShort),
                            None,
                            Some(DaySpace),
                            None,
                            Some(Hour),
                            None,
                            Some(Minute),
                            None,
                            Some(Second),
                            None,
                            Some(Year),
                        ],
                        &[" ", " ", " ", ":", ":", " "],
                    );
                    continue;
                }
                'D' | 'x' => {
                    use Field::*;
                    push_composite(
                        &mut items,
                        &mut literal,
                        &[Some(Month), None, Some(Day), None, Some(YearShort)],
                        &["/", "/"],
                    );
                    continue;
                }
                'F' => {
                    use Field::*;
                    push_composite(
                        &mut items,
                        &mut literal,
                        &[Some(Year), None, Some(Month), None, Some(Day)],
                        &["-", "-"],
                    );
                    continue;
                }
                'r' => {
                    use Field::*;
                    push_composite(
                        &mut items,
                        &mut literal,
                        &[
                            Some(Hour12),
                            None,
                            Some(Minute),
                            None,
                            Some(Second),
                            None,
                            Some(Meridiem),
                        ],
                        &[":", ":", " "],
                    );
                    continue;
                }
                'R' => {
                    use Field::*;
                    push_composite(
                        &mut items,
                        &mut literal,
                        &[Some(Hour), None, Some(Minute)],
                        &[":"],
                    );
                    continue;
                }
                'T' | 'X' => {
                    use Field::*;
                    push_composite(
                        &mut items,
                        &mut literal,
                        &[Some(Hour), None, Some(Minute), None, Some(Second)],
                        &[":", ":"],
                    );
                    continue;
                }
                'a' => &[Field::WeekdayShort],
                'A' => &[Field::WeekdayLong],
                'b' | 'h' => &[Field::MonthShort],
                'B' => &[Field::MonthLong],
                'C' => &[Field::Century],
                'd' => &[Field::Day],
                'e' => &[Field::DaySpace],
                'g' => &[Field::IsoYearShort],
                'G' => &[Field::IsoYear],
                'H' => &[Field::Hour],
                'I' => &[Field::Hour12],
                'j' => &[Field::DayOfYear],
                'k' => &[Field::HourSpace],
                'l' => &[Field::Hour12Space],
                'm' => &[Field::Month],
                'M' => &[Field::Minute],
                'p' => &[Field::Meridiem],
                'S' => &[Field::Second],
                'u' => &[Field::WeekdayMonday],
                'U' => &[Field::WeekSunday],
                'V' => &[Field::IsoWeek],
                'w' => &[Field::WeekdaySunday],
                'W' => &[Field::WeekMonday],
                'y' => &[Field::YearShort],
                'Y' => &[Field::Year],
                'z' => &[Field::Offset],
                'Z' => &[Field::Zone],
                directive => return Err(ClockFormatError::Unsupported { index, directive }),
            };
            flush(&mut items, &mut literal);
            items.extend(expansion.iter().copied().map(Item::Field));
        }
        flush(&mut items, &mut literal);
        Ok(Self {
            source: source.to_string(),
            items,
        })
    }

    /// The format text as supplied.
    pub fn source(&self) -> &str {
        &self.source
    }

    /// Render a wall time in the fixed English locale.
    pub fn format(&self, time: &WallTime) -> String {
        const WEEKDAYS: [&str; 7] = [
            "Sunday",
            "Monday",
            "Tuesday",
            "Wednesday",
            "Thursday",
            "Friday",
            "Saturday",
        ];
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
        let fields = Fields::of(time);
        let mut output = String::new();
        for item in &self.items {
            let field = match item {
                Item::Literal(text) => {
                    output.push_str(text);
                    continue;
                }
                Item::Field(field) => *field,
            };
            let hour12 = match fields.hour % 12 {
                0 => 12,
                hour => hour,
            };
            let _ = match field {
                Field::WeekdayShort => {
                    write!(output, "{}", &WEEKDAYS[fields.weekday as usize][..3])
                }
                Field::WeekdayLong => write!(output, "{}", WEEKDAYS[fields.weekday as usize]),
                Field::MonthShort => {
                    write!(output, "{}", &MONTHS[fields.month as usize - 1][..3])
                }
                Field::MonthLong => write!(output, "{}", MONTHS[fields.month as usize - 1]),
                Field::Century => write!(output, "{:02}", fields.year / 100),
                Field::Day => write!(output, "{:02}", fields.day),
                Field::DaySpace => write!(output, "{:>2}", fields.day),
                Field::IsoYear => write!(output, "{:04}", fields.iso_year),
                Field::IsoYearShort => write!(output, "{:02}", fields.iso_year.rem_euclid(100)),
                Field::Hour => write!(output, "{:02}", fields.hour),
                Field::HourSpace => write!(output, "{:>2}", fields.hour),
                Field::Hour12 => write!(output, "{hour12:02}"),
                Field::Hour12Space => write!(output, "{hour12:>2}"),
                Field::DayOfYear => write!(output, "{:03}", fields.ordinal + 1),
                Field::Month => write!(output, "{:02}", fields.month),
                Field::Minute => write!(output, "{:02}", fields.minute),
                Field::Meridiem => {
                    output.push_str(if fields.hour < 12 { "AM" } else { "PM" });
                    Ok(())
                }
                Field::Second => write!(output, "{:02}", fields.second),
                Field::WeekdayMonday => write!(output, "{}", (fields.weekday + 6) % 7 + 1),
                Field::WeekSunday => {
                    write!(output, "{:02}", (fields.ordinal + 7 - fields.weekday) / 7)
                }
                Field::IsoWeek => write!(output, "{:02}", fields.iso_week),
                Field::WeekdaySunday => write!(output, "{}", fields.weekday),
                Field::WeekMonday => write!(
                    output,
                    "{:02}",
                    (fields.ordinal + 7 - (fields.weekday + 6) % 7) / 7
                ),
                Field::YearShort => write!(output, "{:02}", fields.year % 100),
                Field::Year => write!(output, "{:04}", fields.year),
                Field::Offset => {
                    output.push_str(&offset_text(time.offset_seconds, false));
                    Ok(())
                }
                Field::Zone => {
                    output.push_str(&time.zone());
                    Ok(())
                }
            };
        }
        output
    }
}

fn flush(items: &mut Vec<Item>, literal: &mut String) {
    if !literal.is_empty() {
        items.push(Item::Literal(core::mem::take(literal)));
    }
}

/// Push fields from `pattern`, filling each `None` with the next separator.
fn push_composite(
    items: &mut Vec<Item>,
    literal: &mut String,
    pattern: &[Option<Field>],
    separators: &[&str],
) {
    let mut separators = separators.iter();
    for part in pattern {
        match part {
            Some(field) => {
                flush(items, literal);
                items.push(Item::Field(*field));
            }
            None => literal.push_str(separators.next().expect("composite separator")),
        }
    }
}

fn offset_text(offset: i32, colon: bool) -> String {
    let sign = if offset < 0 { '-' } else { '+' };
    let magnitude = offset.unsigned_abs();
    let (hours, minutes) = (magnitude / 3600, magnitude % 3600 / 60);
    if colon {
        format!("{sign}{hours:02}:{minutes:02}")
    } else {
        format!("{sign}{hours:02}{minutes:02}")
    }
}

struct Fields {
    year: i64,
    month: i64,
    day: i64,
    hour: i64,
    minute: i64,
    second: i64,
    /// Days since Sunday.
    weekday: i64,
    /// Days since January 1.
    ordinal: i64,
    iso_year: i64,
    iso_week: i64,
}

impl Fields {
    fn of(time: &WallTime) -> Self {
        let local = time.local_seconds();
        let days = local.div_euclid(SECONDS_PER_DAY);
        let clock = local.rem_euclid(SECONDS_PER_DAY);
        let (year, month, day) = civil_from_days(days);
        let weekday = (days + 4).rem_euclid(7);
        let ordinal = days - days_from_civil(year, 1, 1);
        // The ISO week belongs to the year that contains its Thursday.
        let thursday = days - (weekday + 6) % 7 + 3;
        let (iso_year, _, _) = civil_from_days(thursday);
        let iso_week = (thursday - days_from_civil(iso_year, 1, 1)) / 7 + 1;
        Self {
            year,
            month,
            day,
            hour: clock / 3600,
            minute: clock % 3600 / 60,
            second: clock % 60,
            weekday,
            ordinal,
            iso_year,
            iso_week,
        }
    }
}

fn leap_year(year: i64) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

fn days_in_month(year: i64, month: i64) -> i64 {
    match month {
        2 if leap_year(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Days from 1970-01-01 in the proleptic Gregorian calendar.
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let day_of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let days = days + 719_468;
    let era = days.div_euclid(146_097);
    let day_of_era = days - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn format(pattern: &str, time: &str) -> String {
        ClockFormat::parse(pattern)
            .unwrap()
            .format(&WallTime::parse(time).unwrap())
    }

    #[test]
    fn formats_clock_date_week_and_zone_fields() {
        let time = "2024-12-30T23:59:58-05:30";
        assert_eq!(format("%H:%M:%S", time), "23:59:58");
        assert_eq!(format("%X|%T|%R", time), "23:59:58|23:59:58|23:59");
        assert_eq!(format("%I %l %p %r", time), "11 11 PM 11:59:58 PM");
        assert_eq!(format("%F %D %x", time), "2024-12-30 12/30/24 12/30/24");
        assert_eq!(
            format("%a %A %b %h %B", time),
            "Mon Monday Dec Dec December"
        );
        assert_eq!(format("%c", time), "Mon Dec 30 23:59:58 2024");
        assert_eq!(format("%C %y %Y %j", time), "20 24 2024 365");
        // 2024-12-30 is a Monday in ISO week 1 of 2025.
        assert_eq!(format("%u %w %U %W %V %G %g", time), "1 1 52 53 01 2025 25");
        assert_eq!(format("%z %Z %%", time), "-0530 UTC-05:30 %");
        assert_eq!(format("%k|%e", "2024-03-05T07:00:00+00:00"), " 7| 5");
        assert_eq!(format("%I %p %Z", "2024-03-05T00:00:00+00:00"), "12 AM UTC");
        assert_eq!(format("[%H] 時", "2024-03-05T12:00:00+00:00"), "[12] 時");
    }

    #[test]
    fn rejects_unsupported_and_malformed_formats() {
        assert_eq!(
            ClockFormat::parse("%H:%Q"),
            Err(ClockFormatError::Unsupported {
                index: 3,
                directive: 'Q'
            })
        );
        assert_eq!(ClockFormat::parse("%H%"), Err(ClockFormatError::Incomplete));
        assert_eq!(
            ClockFormat::parse("%H\n%M"),
            Err(ClockFormatError::ControlCharacter { index: 2 })
        );
        assert!(ClockFormat::parse("%n").is_err());
        assert_eq!(ClockFormat::default().source(), "%X");
    }

    #[test]
    fn parses_and_advances_wall_time() {
        let time = WallTime::parse("2024-12-31T23:59:59+01:00").unwrap();
        assert_eq!(time.unix_seconds(), 1_735_685_999);
        assert_eq!(time.offset_seconds(), 3600);
        let next = time.saturating_add_seconds(1);
        assert_eq!(next.to_rfc3339(), "2025-01-01T00:00:00+01:00");
        assert_eq!(WallTime::EPOCH.to_rfc3339(), "1970-01-01T00:00:00+00:00");
        assert_eq!(
            WallTime::parse("2023-02-29T00:00:00+00:00"),
            Err(WallTimeError::OutOfRange)
        );
        assert_eq!(
            WallTime::parse("2024-01-01T00:00:00Z"),
            Err(WallTimeError::Malformed)
        );
        assert_eq!(
            WallTime::parse("2024-01-01T24:00:00+00:00"),
            Err(WallTimeError::OutOfRange)
        );
        assert_eq!(
            WallTime::parse("9999-12-31T23:59:59+00:00")
                .unwrap()
                .saturating_add_seconds(5)
                .to_rfc3339(),
            "9999-12-31T23:59:59+00:00"
        );
        assert_eq!(WallTime::EPOCH.with_zone("CET").unwrap().zone(), "CET");
        assert_eq!(
            WallTime::EPOCH.with_zone(" "),
            Err(WallTimeError::InvalidZone)
        );
        assert_eq!(WallTime::new(0, 86_400), Err(WallTimeError::OutOfRange));
    }
}
