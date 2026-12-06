//! The WebAssembly demos, driven natively through the same packets and
//! exported functions the page uses.

use std::time::Duration;

use serde_json::{Value, json};
use termite::WallTime;
use termite_web::{DEMOS, Demo, Reply};

const MODIFIERS: &str = r#"{"shift": false, "control": false, "alt": false, "super_key": false}"#;

fn packet(message: Value) -> Vec<u8> {
    json!({"version": 1, "message": message})
        .to_string()
        .into_bytes()
}

fn connect(columns: u16, rows: u16) -> Vec<u8> {
    packet(json!({
        "kind": "connect",
        "input": {"mouse": true, "paste": true, "focus": true, "key_phases": true},
        "columns": columns, "rows": rows,
    }))
}

fn modifiers() -> Value {
    serde_json::from_str(MODIFIERS).expect("modifiers")
}

fn key(key: Value) -> Vec<u8> {
    packet(
        json!({"kind": "input", "input": {"kind": "key", "key": key, "phase": "press", "modifiers": modifiers()}}),
    )
}

fn pointer(column: usize, row: usize, gesture: Value) -> Vec<u8> {
    packet(json!({"kind": "input", "input": {
        "kind": "pointer", "column": column, "row": row, "pointer": gesture, "modifiers": modifiers(),
    }}))
}

/// A demo with its page clock and the last painted screen.
struct Page {
    demo: Demo,
    now: Duration,
    screen: Vec<String>,
}

impl Page {
    fn open(name: &str, columns: u16, rows: u16) -> Self {
        let wall = WallTime::new(1_750_000_000, 0).expect("wall time");
        let demo = Demo::open(name, wall).expect("demo").expect("known demo");
        let mut page = Self {
            demo,
            now: Duration::from_secs(1),
            screen: Vec::new(),
        };
        page.send(&connect(columns, rows));
        page
    }

    fn send(&mut self, packet: &[u8]) -> Value {
        self.now += Duration::from_millis(40);
        let Reply { status, body } = self.demo.handle(packet, self.now);
        assert_eq!(status, 200, "{body}");
        let payload: Value = serde_json::from_str(&body).expect("frame response");
        if let Some(frame) = payload["frame"].as_object() {
            let columns = frame["columns"].as_u64().expect("columns") as usize;
            self.screen = frame["cells"]
                .as_array()
                .expect("cells")
                .chunks(columns)
                .map(|row| {
                    row.iter()
                        .map(|cell| cell["symbol"].as_str().unwrap_or(""))
                        .collect()
                })
                .collect();
        }
        payload
    }

    fn type_text(&mut self, text: &str) {
        for character in text.chars() {
            self.send(&key(json!({"character": character.to_string()})));
        }
    }

    fn shows(&self, text: &str) -> bool {
        self.screen.iter().any(|row| row.contains(text))
    }

    /// Click the first painted occurrence of `text`.
    fn click(&mut self, text: &str) {
        let (row, column) = self
            .screen
            .iter()
            .enumerate()
            .find_map(|(row, line)| {
                let byte = line.find(text)?;
                Some((row, line[..byte].chars().count()))
            })
            .unwrap_or_else(|| panic!("{text:?} is not on screen:\n{}", self.screen.join("\n")));
        self.send(&pointer(column, row, json!({"down": "left"})));
        self.send(&pointer(column, row, json!({"up": "left"})));
    }

    fn dump(&self) -> String {
        self.screen.join("\n")
    }
}

#[test]
fn every_listed_demo_opens_and_unknown_names_do_not() {
    let wall = WallTime::EPOCH;
    for name in DEMOS {
        let demo = Demo::open(name, wall.clone()).expect("demo");
        demo.expect("listed demo").close().expect("close");
    }
    assert!(Demo::open("missing", wall).expect("no error").is_none());
}

#[test]
fn the_calculator_computes_typed_and_clicked_keys() {
    let mut page = Page::open("calculator", 60, 29);
    assert!(page.shows("÷"), "{}", page.dump());
    page.type_text("12*3");
    page.send(&key(json!("enter")));
    assert!(page.shows("12 × 3 ="), "{}", page.dump());
    // The value row is in large digits; clicking keys chains on the result.
    page.click("÷");
    page.click(" 4 ");
    page.click("=");
    assert!(page.shows("36 ÷ 4 ="), "{}", page.dump());
    page.type_text("c");
    assert!(!page.shows("÷ 4 ="), "{}", page.dump());
}

#[test]
fn the_counter_counts_button_clicks() {
    let mut page = Page::open("counter", 20, 4);
    assert!(page.shows("Count: 0"), "{}", page.dump());
    page.click("[+]");
    page.click("[+]");
    assert!(page.shows("Count: 2"), "{}", page.dump());
    page.click("[-]");
    assert!(page.shows("Count: 1"), "{}", page.dump());
    // Escape quits the native app; the page ignores it and keeps counting.
    page.send(&key(json!("escape")));
    page.click("[+]");
    assert!(page.shows("Count: 2"), "{}", page.dump());
}

#[test]
fn the_todo_list_adds_and_ticks_tasks() {
    let mut page = Page::open("todo", 64, 18);
    assert!(page.shows("0 of 3 done"), "{}", page.dump());
    page.type_text("Ship it");
    page.send(&key(json!("enter")));
    assert!(page.shows("[ ] Ship it"), "{}", page.dump());
    assert!(page.shows("0 of 4 done"), "{}", page.dump());
    page.click("Buy milk");
    assert!(page.shows("[x] Buy milk"), "{}", page.dump());
    assert!(page.shows("1 of 4 done"), "{}", page.dump());
}

#[test]
fn the_monitor_samples_on_the_heartbeat_and_answers_keys() {
    let mut page = Page::open("monitor", 120, 44);
    assert!(page.shows("termite sysmon"), "{}", page.dump());
    assert!(page.shows("up 3d 04:12:00"), "{}", page.dump());
    assert!(page.shows("Per-core load"), "{}", page.dump());
    // Idle refreshes advance the clock; the next packet samples the new second.
    page.now += Duration::from_secs(1);
    page.send(&packet(json!({"kind": "refresh"})));
    page.send(&packet(json!({"kind": "refresh"})));
    assert!(page.shows("up 3d 04:12:01"), "{}", page.dump());
    page.now += Duration::from_secs(2);
    page.send(&packet(json!({"kind": "refresh"})));
    page.send(&packet(json!({"kind": "refresh"})));
    assert!(page.shows("up 3d 04:12:03"), "{}", page.dump());
    page.type_text("?");
    assert!(page.shows("close this help"), "{}", page.dump());
    page.type_text(" ");
    assert!(page.shows("PAUSED"), "{}", page.dump());
    // A narrow page collapses the side panels.
    page.send(&packet(
        json!({"kind": "input", "input": {"kind": "resize", "columns": 72, "rows": 32}}),
    ));
    assert!(!page.shows("Per-core load"), "{}", page.dump());
    assert!(page.shows("CPU · last 3 min"), "{}", page.dump());
}

#[test]
fn page_time_advances_the_demo_clock() {
    let mut page = Page::open("counter", 20, 4);
    let start = page.demo.session().wall_time().expect("wall time");
    assert_eq!(start.unix_seconds(), 1_750_000_000);
    page.now += Duration::from_secs(3);
    page.send(&packet(json!({"kind": "refresh"})));
    let later = page.demo.session().wall_time().expect("wall time");
    assert_eq!(later.unix_seconds(), 1_750_000_003);
}

#[test]
fn refusals_carry_the_browser_hosts_status() {
    let wall = WallTime::EPOCH;
    let mut demo = Demo::open("counter", wall).expect("demo").expect("counter");
    let reply = demo.handle(&key(json!("enter")), Duration::ZERO);
    assert_eq!(
        reply,
        Reply {
            status: 409,
            body: "invalid session state or viewport".into()
        }
    );
    assert_eq!(demo.handle(b"[]", Duration::ZERO).status, 400);
    assert_eq!(demo.handle(&connect(20, 4), Duration::ZERO).status, 200);
    let goodbye = packet(json!({"kind": "disconnect"}));
    assert_eq!(
        demo.handle(&goodbye, Duration::ZERO),
        Reply {
            status: 200,
            body: "null".into()
        }
    );
    let future = json!({"version": 2, "message": {"kind": "refresh"}}).to_string();
    let mut demo = Demo::open("counter", WallTime::EPOCH)
        .expect("demo")
        .expect("counter");
    demo.handle(&connect(20, 4), Duration::ZERO);
    assert_eq!(demo.handle(future.as_bytes(), Duration::ZERO).status, 400);
    assert_eq!(demo.handle(&connect(20, 4), Duration::ZERO).status, 400);
}

/// Write `bytes` into the module's input buffer, as the page script does.
fn put(bytes: &[u8]) -> usize {
    let pointer = termite_web::termite_web_buffer(bytes.len());
    // SAFETY: the buffer has exactly `bytes.len()` writable bytes until the next call.
    unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), pointer, bytes.len()) };
    bytes.len()
}

fn reply() -> String {
    let length = termite_web::termite_web_reply_length();
    // SAFETY: the reply buffer holds `length` initialized bytes until the next send.
    let bytes = unsafe { std::slice::from_raw_parts(termite_web::termite_web_reply(), length) };
    String::from_utf8(bytes.to_vec()).expect("UTF-8 reply")
}

#[test]
fn the_exported_functions_run_a_demo_by_handle() {
    assert_eq!(termite_web::termite_web_open(put(b"nope"), 0.0, 0), 0);
    assert_eq!(termite_web::termite_web_open(put(&[0xff]), 0.0, 0), 0);
    let handle = termite_web::termite_web_open(put(b"counter"), 1_750_000_000.5, -10_800);
    assert_ne!(handle, 0);
    let status = termite_web::termite_web_send(handle, put(&connect(20, 4)), 5.0);
    assert_eq!(status, 200);
    let payload: Value = serde_json::from_str(&reply()).expect("frame");
    assert_eq!(payload["sequence"], 1);
    assert_eq!(payload["frame"]["columns"], 20);
    // A second demo has its own session.
    let other = termite_web::termite_web_open(put(b"calculator"), f64::NAN, 0);
    assert_ne!(other, handle);
    assert_eq!(
        termite_web::termite_web_send(other, put(&key(json!("enter"))), 0.0),
        409
    );
    assert_eq!(reply(), "invalid session state or viewport");
    termite_web::termite_web_close(handle);
    termite_web::termite_web_close(handle);
    assert_eq!(
        termite_web::termite_web_send(handle, put(&connect(20, 4)), 9.0),
        0
    );
    assert_eq!(termite_web::termite_web_send(0, put(b"{}"), 0.0), 0);
    termite_web::termite_web_close(other);
}
