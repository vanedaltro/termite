//! Shared helpers for Termite's fuzz targets.
//!
//! The targets drive the public API: headless sessions, the JSON scene
//! protocol in `termite::document`, the C ABI in `termite_ffi` and a few
//! standalone parsers. A harness never catches a panic: `libfuzzer-sys`
//! aborts on the first one, and that abort is the crash to fix in the
//! library.
//!
//! A few requests are skipped or clamped because they would make a run
//! slow for reasons unrelated to correctness (each is listed in
//! [`sanitize`]). Those limits belong to the harness, not to the library.

use serde_json::{Map, Number, Value};
use termite::{Session, Size, Theme, document};

pub mod xterm;

/// The most requests one input runs, so each execution stays short.
pub const MAX_REQUESTS: usize = 96;
/// The largest headless terminal a harness creates or resizes to.
pub const MAX_COLUMNS: u16 = 240;
pub const MAX_ROWS: u16 = 120;

/// Every replay fixture, as `(name, contents)`, for templates and scenes.
pub const FIXTURES: &[(&str, &str)] = &include!(concat!(env!("OUT_DIR"), "/fixtures.rs"));

/// Every fixture's requests, parsed once per process.
pub fn parsed_fixtures() -> &'static [(&'static str, Vec<Value>)] {
    static PARSED: std::sync::OnceLock<Vec<(&'static str, Vec<Value>)>> =
        std::sync::OnceLock::new();
    PARSED.get_or_init(|| {
        FIXTURES
            .iter()
            .map(|(name, contents)| (*name, fixture_requests(contents)))
            .collect()
    })
}

/// The parsed requests of one fixture by name.
pub fn fixture(name: &str) -> &'static [Value] {
    parsed_fixtures()
        .iter()
        .find(|(fixture, _)| *fixture == name)
        .map_or(&[], |(_, requests)| requests.as_slice())
}

/// A headless session of a clamped size.
pub fn headless(columns: u16, rows: u16) -> Session {
    let size = Size::new(columns.clamp(1, MAX_COLUMNS), rows.clamp(1, MAX_ROWS));
    Session::headless(size, Theme::default()).expect("headless session")
}

/// The scene-protocol requests of a fixture, in order. Fixtures store either
/// `{"request": ..., "expect": ...}` lines or bare requests.
pub fn fixture_requests(contents: &str) -> Vec<Value> {
    contents
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .map(|value| match value {
            Value::Object(mut object) if object.contains_key("request") => {
                object.remove("request").unwrap_or(Value::Null)
            }
            other => other,
        })
        .collect()
}

/// Requests a harness never runs: they reach the file system or bind a
/// socket, which a fuzzer must not do.
const SKIPPED_OPERATIONS: &[&str] = &["watch_stylesheet", "devtools_start"];

/// Make a request safe and fast to run, or return `false` to skip it.
///
/// - Every `timeout_ms` becomes 0, so a headless poll never sleeps.
/// - Terminal resizes are clamped to [`MAX_COLUMNS`] x [`MAX_ROWS`].
/// - File-system and socket operations are skipped.
pub fn sanitize(request: &mut Value) -> bool {
    let Some(object) = request.as_object_mut() else {
        return true;
    };
    if let Some(op) = object.get("op").and_then(Value::as_str)
        && SKIPPED_OPERATIONS.contains(&op)
    {
        return false;
    }
    clamp_timeouts(object);
    if let Some(input) = object.get_mut("input").and_then(Value::as_object_mut)
        && input.get("kind").and_then(Value::as_str) == Some("resize")
    {
        clamp_number(input, "columns", u64::from(MAX_COLUMNS));
        clamp_number(input, "rows", u64::from(MAX_ROWS));
    }
    true
}

fn clamp_timeouts(object: &mut Map<String, Value>) {
    for (name, value) in object.iter_mut() {
        if name == "timeout_ms" {
            *value = Value::from(0);
        } else if let Value::Object(inner) = value {
            clamp_timeouts(inner);
        } else if let Value::Array(items) = value {
            for item in items {
                if let Value::Object(inner) = item {
                    clamp_timeouts(inner);
                }
            }
        }
    }
}

fn clamp_number(object: &mut Map<String, Value>, name: &str, max: u64) {
    if let Some(value) = object.get_mut(name)
        && let Some(number) = value.as_u64()
        && number > max
    {
        *value = Value::from(max);
    }
}

/// Run one request. Errors are expected; only a panic, a hang or a memory
/// error is a finding.
pub fn execute(session: &mut Session, mut request: Value) {
    if sanitize(&mut request) {
        let _ = document::execute(session, &request.to_string());
    }
}

/// Run newline-separated requests. A line that is not JSON still reaches the
/// protocol parser as text, so syntax errors are exercised too.
pub fn run_lines(session: &mut Session, text: &str) {
    for line in text.lines().take(MAX_REQUESTS) {
        match serde_json::from_str::<Value>(line) {
            Ok(request) => execute(session, request),
            Err(_) => {
                let _ = document::execute(session, line);
            }
        }
    }
}

/// Draw the session and read every snapshot form the bindings use.
pub fn render(session: &mut Session) {
    if let Ok(frame) = session.draw() {
        let _ = frame.snapshot_bytes();
        let _ = frame.snapshot_attributed_bytes();
    }
    for op in ["snapshot_text", "snapshot_svg", "snapshot_attributed"] {
        let _ = document::execute(session, &format!(r#"{{"op":"{op}"}}"#));
    }
}

/// Numbers at the edges of every numeric type the protocol reads.
pub const EXTREME_INTEGERS: &[i64] = &[
    i64::MIN,
    i64::MIN + 1,
    i64::MAX,
    i64::MAX - 1,
    i32::MIN as i64,
    i32::MAX as i64,
    u32::MAX as i64,
    u16::MAX as i64,
    u16::MAX as i64 + 1,
    i16::MIN as i64,
    -1,
    0,
    1,
    2,
];

/// Finite floats at the edges of `f64`; JSON cannot carry NaN or infinity.
pub const EXTREME_FLOATS: &[f64] = &[
    f64::MAX,
    f64::MIN,
    f64::MIN_POSITIVE,
    -f64::MIN_POSITIVE,
    5e-324,
    1e300,
    -1e300,
    9.007_199_254_740_993e15,
    -0.0,
    0.5,
];

/// Every `f64` the Rust API accepts, including the non-finite ones.
pub const EXTREME_F64: &[f64] = &[
    f64::NAN,
    f64::INFINITY,
    f64::NEG_INFINITY,
    f64::MAX,
    f64::MIN,
    f64::MIN_POSITIVE,
    5e-324,
    1e300,
    -1e300,
    -0.0,
    0.0,
    1.0,
    -1.0,
    0.5,
];

/// Pick an extreme number for a JSON value from one fuzz byte.
pub fn extreme_number(byte: u8) -> Value {
    let integers = EXTREME_INTEGERS.len();
    let index = usize::from(byte) % (integers + EXTREME_FLOATS.len() + 1);
    if index < integers {
        Value::from(EXTREME_INTEGERS[index])
    } else if index < integers + EXTREME_FLOATS.len() {
        Number::from_f64(EXTREME_FLOATS[index - integers]).map_or(Value::Null, Value::Number)
    } else {
        Value::from(u64::MAX)
    }
}

/// Fields that identify things rather than measure them; replacing them
/// only produces lookup errors.
const IDENTITY_FIELDS: &[&str] = &["key", "action", "owner", "parent", "timeout_ms", "version"];

/// Replace numbers in `value` with extreme ones, driven by `bytes`. Each
/// number consumes one byte: below `rate` it is replaced.
pub fn mutate_numbers(value: &mut Value, bytes: &mut impl Iterator<Item = u8>, rate: u8) {
    match value {
        Value::Number(_) => {
            if let (Some(roll), Some(pick)) = (bytes.next(), bytes.next())
                && roll < rate
            {
                *value = extreme_number(pick);
            }
        }
        Value::Array(items) => {
            for item in items {
                mutate_numbers(item, bytes, rate);
            }
        }
        Value::Object(object) => {
            for (name, item) in object.iter_mut() {
                if !IDENTITY_FIELDS.contains(&name.as_str()) {
                    mutate_numbers(item, bytes, rate);
                }
            }
        }
        _ => {}
    }
}
