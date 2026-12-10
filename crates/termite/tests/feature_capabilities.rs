use serde_json::{Value, json};
use termite::{Session, Size, Theme, document};

fn execute(session: &mut Session, request: Value) -> Result<Value, document::DocumentError> {
    document::execute(session, &request.to_string())
}

fn header_capabilities() -> Vec<(String, u64)> {
    let header = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../termite-ffi/include/termite.h"
    ))
    .unwrap();
    header
        .lines()
        .filter_map(|line| line.strip_prefix("#define TERMITE_CAP_"))
        .map(|line| {
            let (name, value) = line.split_once(" UINT64_C(").unwrap();
            let value = value.strip_suffix(')').unwrap().parse().unwrap();
            (name.to_ascii_lowercase(), value)
        })
        .collect()
}

#[test]
fn catalog_names_are_sorted_unique_and_lowercase() {
    let names = document::feature_capabilities();
    assert!(names.windows(2).all(|pair| pair[0] < pair[1]));
    assert!(names.iter().all(|name| {
        !name.is_empty()
            && name.starts_with(|c: char| c.is_ascii_lowercase())
            && name
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
    }));
    assert_eq!(
        names.len(),
        document::LEGACY_FEATURES.len() + document::NAMED_FEATURES.len()
    );
    assert_eq!(names, document::feature_capabilities());
}

#[test]
fn legacy_names_follow_the_installed_header_bits() {
    let declared = header_capabilities();
    assert_eq!(declared.len(), document::LEGACY_FEATURES.len());
    for (bit, ((name, value), legacy)) in declared.iter().zip(document::LEGACY_FEATURES).enumerate()
    {
        assert_eq!(name, legacy);
        assert_eq!(*value, 1 << bit);
    }
    let mask: u64 = declared.iter().map(|(_, value)| value).sum();
    assert_eq!(mask, (1 << 63) - 1);
}

#[test]
fn named_features_have_no_legacy_bit() {
    for &(name, minor) in document::NAMED_FEATURES {
        assert!(!document::LEGACY_FEATURES.contains(&name), "{name}");
        // ABI 1.63 assigned the last legacy bit.
        assert!(minor > 63, "{name}");
        assert!(document::feature_capabilities().contains(&name));
    }
    let names: Vec<_> = document::NAMED_FEATURES
        .iter()
        .map(|(name, _)| *name)
        .collect();
    assert_eq!(
        names,
        [
            "radio_modes",
            "text_input",
            "input_composition",
            "text_width_probe",
            "text_width_profiles",
            "frame_caret",
            "bidi_text",
            "screen_reader_mode",
            "unicode_line_breaks",
            "timer_continue",
        ]
    );
    assert_eq!(document::NAMED_FEATURES[0], ("radio_modes", 93));
    // Text and composition inputs arrived in ABI 1.141.
    assert!(
        document::NAMED_FEATURES[1..3]
            .iter()
            .all(|(_, minor)| *minor == 141)
    );
    // Text width profiles and the width probe arrived in ABI 1.142.
    assert!(
        document::NAMED_FEATURES[3..5]
            .iter()
            .all(|(_, minor)| *minor == 142)
    );
    // The frame caret, `frame_state` and the editor preedit arrived in ABI 1.144.
    assert_eq!(document::NAMED_FEATURES[5], ("frame_caret", 144));
    // Bidirectional text arrived in ABI 1.145.
    assert_eq!(document::NAMED_FEATURES[6], ("bidi_text", 145));
    // The screen-reader mode arrived in ABI 1.146.
    assert_eq!(document::NAMED_FEATURES[7], ("screen_reader_mode", 146));
    // `text-wrap: unicode` (UAX #14 line breaking) arrived in ABI 1.147.
    assert_eq!(document::NAMED_FEATURES[8], ("unicode_line_breaks", 147));
    // The `continue` timer control arrived in ABI 1.148.
    assert_eq!(document::NAMED_FEATURES[9], ("timer_continue", 148));
}

#[test]
fn operation_reports_the_shared_catalog_for_any_session() {
    let mut session = Session::headless(Size::new(4, 2), Theme::default()).unwrap();
    let expected = json!({ "features": document::feature_capabilities() });
    assert_eq!(
        execute(&mut session, json!({"op":"feature_capabilities"})).unwrap(),
        expected
    );
    execute(
        &mut session,
        json!({"op":"submit","root":{"kind":"label","key":1,"text":"Hi"}}),
    )
    .unwrap();
    assert_eq!(
        execute(&mut session, json!({"op":"feature_capabilities"})).unwrap(),
        expected
    );
    let mut other = Session::headless(Size::new(9, 3), Theme::default()).unwrap();
    assert_eq!(
        execute(&mut other, json!({"op":"feature_capabilities"})).unwrap(),
        expected
    );
    session.close().unwrap();
    assert_eq!(
        execute(&mut session, json!({"op":"feature_capabilities"})).unwrap(),
        expected
    );
}

#[test]
fn malformed_and_unknown_requests_are_rejected_without_changes() {
    let mut session = Session::headless(Size::new(4, 1), Theme::default()).unwrap();
    execute(
        &mut session,
        json!({"op":"submit","root":{"kind":"label","key":1,"text":"Hi"}}),
    )
    .unwrap();
    let before = session.draw().unwrap();
    assert!(matches!(
        execute(
            &mut session,
            json!({"op":"feature_capabilities","name":"radio_modes"})
        ),
        Err(document::DocumentError::Syntax(_))
    ));
    // A library that predates the operation rejects it the same way as any
    // unknown operation, so consumers check the ABI minor before asking.
    assert!(matches!(
        execute(&mut session, json!({"op":"named_features"})),
        Err(document::DocumentError::Syntax(_))
    ));
    assert_eq!(session.draw().unwrap(), before);
}
