//! Requests reject every key they do not define (API-05).

use serde_json::{Value, json};
use termite::{Session, Size, Theme, document};

const FIXTURE: &str = include_str!("../../../tests/fixtures/unknown-fields.ndjson");

fn session() -> Session {
    Session::headless(Size::new(30, 8), Theme::default()).unwrap()
}

fn execute(session: &mut Session, request: &Value) -> Result<Value, document::DocumentError> {
    document::execute(session, &request.to_string())
}

/// The protocol reply's message: the wrapped error's text.
fn detail(error: &document::DocumentError) -> String {
    std::error::Error::source(error).map_or_else(|| error.to_string(), ToString::to_string)
}

/// Each `reject` step of the shared fixture fails as a syntax error, and
/// leaves the session able to answer the steps after it.
#[test]
fn the_unknown_fields_fixture_rejects_each_stray_key() {
    let mut session = session();
    let mut rejected = 0;
    for (line, step) in FIXTURE.lines().enumerate() {
        let step: Value = serde_json::from_str(step).unwrap();
        let result = execute(&mut session, &step["request"]);
        if step["reject"] == true {
            rejected += 1;
            let Err(error) = result else {
                panic!("line {}: accepted {}", line + 1, step["request"]);
            };
            assert!(
                matches!(error, document::DocumentError::Syntax(_)),
                "line {}: {error:?}",
                line + 1
            );
        } else if let Err(error) = result {
            panic!("line {}: {}", line + 1, detail(&error));
        }
    }
    assert!(rejected >= 10);
}

#[test]
fn rejections_name_the_stray_key() {
    let mut session = session();
    let detail =
        |session: &mut Session, request: Value| detail(&execute(session, &request).unwrap_err());
    let message = detail(&mut session, json!({"op":"theme_names","x":1}));
    assert!(message.contains("unknown field `x`"), "{message}");
    let message = detail(
        &mut session,
        json!({"op":"input","input":{"kind":"enter","shift":true}}),
    );
    assert!(message.contains("unknown field `shift`"), "{message}");
    // A node names its kind's fields and the keys every node shares.
    let message = detail(
        &mut session,
        json!({"op":"submit","root":{"kind":"label","key":1,"text":"a","toltip":"x"}}),
    );
    assert!(
        message.contains("unknown field `toltip`, expected `text`, or a key every node accepts"),
        "{message}"
    );
    let message = detail(
        &mut session,
        json!({"op":"submit","root":{"kind":"column","key":1,"children":[
            {"kind":"separator","key":2,"text":"x"}
        ]}}),
    );
    assert!(
        message.contains("unknown field `text`, expected a key every node accepts"),
        "{message}"
    );
}

/// Every shared node key still works on any kind, nested or at the root.
#[test]
fn shared_node_keys_are_accepted_on_every_kind() {
    let mut session = session();
    let request = json!({"op":"submit","root":{"kind":"column","key":1,"id":"root",
    "classes":["page"],"style":{"bold":true},"help":"Help","maximizable":true,
    "border_title":"Title","border_subtitle":"Subtitle",
    "tooltip":"Tip","mount":"immediate","item_grid":{"min_column_width":4},
    "loading":false,"focusable":true,"accessible":{"name":"Page"},
    "children":[
        {"kind":"separator","key":2,"tooltip":"Between"},
        {"kind":"loading_indicator","key":3,"classes":["busy"]},
        {"kind":"label","key":4,"text":"a","selectable":true},
        {"kind":"row","key":5,"mount":"staged","stage_interval_ms":5,"children":[]}
    ]}});
    execute(&mut session, &request).unwrap();
    let keys = execute(&mut session, &json!({"op":"query","selector":".busy"})).unwrap();
    assert_eq!(keys["keys"], json!([3]));
}
