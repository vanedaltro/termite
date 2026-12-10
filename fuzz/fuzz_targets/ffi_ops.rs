//! The C ABI through an arbitrary sequence of calls.
//!
//! Sessions are opened, fed node arrays, scene-protocol requests (valid
//! fixture requests or raw bytes, including invalid UTF-8), injected input,
//! polls, wakes, posts (also from another thread), wait-handle and deadline
//! queries, draws and snapshot reads with small buffers, then closed, in any
//! order and with stale or made-up handles. A call may fail; it must never
//! report `TERMITE_PANIC` (7) or crash. Only headless sessions are opened,
//! since a live one would take over the fuzzer's terminal.
#![no_main]

use std::ptr;

use arbitrary::Arbitrary;
use libfuzzer_sys::fuzz_target;
use termite_ffi::*;
use termite_fuzz::parsed_fixtures;

const PANIC: i32 = 7;

#[derive(Arbitrary, Debug)]
struct FuzzNode {
    key: u8,
    action: u8,
    text: Option<String>,
    parent: u8,
    kind: u8,
    flags: u8,
    foreground: u32,
    background: u32,
    bold: u8,
}

#[derive(Arbitrary, Debug)]
enum Request {
    Fixture { fixture: u16, line: u16 },
    Raw(Vec<u8>),
    Empty,
    Null { length: u8 },
}

#[derive(Arbitrary, Debug)]
enum Op {
    Open {
        columns: u16,
        rows: u16,
    },
    OpenWithOptions {
        columns: u16,
        rows: u16,
        raw: Option<Vec<u8>>,
    },
    OpenInvalid {
        headless: u32,
    },
    Close {
        slot: u8,
    },
    Submit {
        slot: u8,
        nodes: Vec<FuzzNode>,
    },
    Runtime {
        slot: u8,
        request: Request,
    },
    RuntimeReply {
        slot: u8,
        capacity: u8,
    },
    Inject {
        slot: u8,
        kind: u32,
        columns: u16,
        rows: u16,
    },
    Poll {
        slot: u8,
    },
    Waker {
        slot: u8,
    },
    Wake {
        slot: u8,
    },
    Post {
        slot: u8,
        tag: u64,
        payload: Option<Vec<u8>>,
        bogus_length: bool,
    },
    PostFromThread {
        slot: u8,
        tag: u64,
        count: u8,
    },
    WaitHandle {
        slot: u8,
    },
    NextDeadline {
        slot: u8,
    },
    Draw {
        slot: u8,
    },
    Snapshot {
        slot: u8,
        capacity: u8,
        attributed: bool,
    },
    LastError {
        slot: u8,
        capacity: u8,
        thread: bool,
    },
    Queries,
}

struct State {
    handles: Vec<u64>,
}

impl State {
    /// An open handle, a closed one, or one that never existed.
    fn handle(&self, slot: u8) -> u64 {
        match self.handles.len() {
            0 => u64::from(slot),
            count => match slot % 8 {
                7 => u64::MAX - u64::from(slot),
                _ => self.handles[usize::from(slot) % count],
            },
        }
    }
}

fn check(status: i32, call: &str) {
    assert_ne!(status, PANIC, "{call} reported TERMITE_PANIC");
}

fn fixture_request(fixture: u16, line: u16) -> Vec<u8> {
    let fixtures = parsed_fixtures();
    let (_, requests) = &fixtures[usize::from(fixture) % fixtures.len()];
    if requests.is_empty() {
        return Vec::new();
    }
    let mut request = requests[usize::from(line) % requests.len()].clone();
    if !termite_fuzz::sanitize(&mut request) {
        return Vec::new();
    }
    request.to_string().into_bytes()
}

fn raw_request(mut bytes: Vec<u8>) -> Vec<u8> {
    // Keep raw requests from asking a headless poll to sleep.
    if let Ok(text) = std::str::from_utf8(&bytes)
        && let Ok(mut value) = serde_json::from_str::<serde_json::Value>(text)
    {
        if !termite_fuzz::sanitize(&mut value) {
            return Vec::new();
        }
        bytes = value.to_string().into_bytes();
    }
    bytes
}

fn submit(handle: u64, nodes: &[FuzzNode]) {
    let texts: Vec<Option<&[u8]>> = nodes
        .iter()
        .map(|node| node.text.as_deref().map(str::as_bytes))
        .collect();
    let wire: Vec<TermiteNode> = nodes
        .iter()
        .zip(&texts)
        .enumerate()
        .map(|(index, (node, text))| TermiteNode {
            key: u64::from(node.key),
            action: u64::from(node.action),
            text: text.map_or(ptr::null(), <[u8]>::as_ptr),
            text_length: text.map_or(0, |text| text.len() as u32),
            parent: if index == 0 {
                u32::MAX
            } else {
                u32::from(node.parent)
            },
            kind: u32::from(node.kind % 8),
            flags: u32::from(node.flags),
            style: TermiteStyle {
                foreground: node.foreground,
                background: node.background,
                bold: u32::from(node.bold),
            },
        })
        .collect();
    let pointer = if wire.is_empty() {
        ptr::null()
    } else {
        wire.as_ptr()
    };
    check(
        unsafe { termite_submit(handle, pointer, wire.len() as u32) },
        "termite_submit",
    );
}

fn run(state: &mut State, op: Op) {
    match op {
        Op::Open { columns, rows } => {
            let mut handle = 0;
            let status = unsafe { termite_open(1, columns % 300, rows % 200, &mut handle) };
            check(status, "termite_open");
            if status == 0 {
                state.handles.push(handle);
            }
        }
        Op::OpenWithOptions { columns, rows, raw } => {
            let mut document = serde_json::json!({"version": 1, "options": {
                "backend": "memory",
                "viewport": {"kind": "headless", "columns": columns % 300, "rows": rows % 200},
            }});
            // Fuzzed input modes, but always a headless session: a live one
            // would take over the fuzzer's terminal.
            if let Some(raw) =
                raw.and_then(|raw| serde_json::from_slice::<serde_json::Value>(&raw).ok())
            {
                document["options"]["input"] = raw;
            }
            let document = document.to_string().into_bytes();
            let mut handle = 0;
            let status = unsafe {
                termite_open_with_options(document.as_ptr(), document.len(), &mut handle)
            };
            check(status, "termite_open_with_options");
            if status == 0 {
                state.handles.push(handle);
            }
            let mut ignored = 0;
            check(
                unsafe { termite_open_with_options(document.as_ptr(), 0, &mut ignored) },
                "termite_open_with_options",
            );
        }
        Op::OpenInvalid { headless } => {
            if headless > 1 {
                let mut handle = 0;
                check(
                    unsafe { termite_open(headless, 10, 4, &mut handle) },
                    "termite_open",
                );
            }
            check(
                unsafe { termite_open(1, 10, 4, ptr::null_mut()) },
                "termite_open",
            );
        }
        Op::Close { slot } => {
            let handle = state.handle(slot);
            check(termite_close(handle), "termite_close");
        }
        Op::Submit { slot, nodes } => submit(state.handle(slot), &nodes),
        Op::Runtime { slot, request } => {
            let handle = state.handle(slot);
            let (bytes, null_length) = match request {
                Request::Fixture { fixture, line } => (fixture_request(fixture, line), None),
                Request::Raw(bytes) => (raw_request(bytes), None),
                Request::Empty => (Vec::new(), None),
                Request::Null { length } => (Vec::new(), Some(usize::from(length))),
            };
            let status = match null_length {
                Some(length) => unsafe { termite_runtime(handle, ptr::null(), length) },
                None if bytes.is_empty() => unsafe { termite_runtime(handle, ptr::null(), 0) },
                None => unsafe { termite_runtime(handle, bytes.as_ptr(), bytes.len()) },
            };
            check(status, "termite_runtime");
        }
        Op::RuntimeReply { slot, capacity } => {
            let handle = state.handle(slot);
            let mut buffer = vec![0_u8; usize::from(capacity)];
            let mut required = 0;
            let output = if capacity == 0 {
                ptr::null_mut()
            } else {
                buffer.as_mut_ptr()
            };
            check(
                unsafe { termite_runtime_reply(handle, output, buffer.len(), &mut required) },
                "termite_runtime_reply",
            );
        }
        Op::Inject {
            slot,
            kind,
            columns,
            rows,
        } => {
            let status = termite_inject(state.handle(slot), kind % 12, columns % 300, rows % 200);
            check(status, "termite_inject");
        }
        Op::Poll { slot } => {
            let mut event = TermiteEvent {
                action: 0,
                kind: 0,
                columns: 0,
                rows: 0,
            };
            check(
                unsafe { termite_poll(state.handle(slot), 0, &mut event) },
                "termite_poll",
            );
            check(
                unsafe { termite_poll(state.handle(slot), 0, ptr::null_mut()) },
                "termite_poll",
            );
        }
        Op::Waker { slot } => {
            let mut waker = 0;
            check(
                unsafe { termite_waker(state.handle(slot), &mut waker) },
                "termite_waker",
            );
        }
        Op::Wake { slot } => check(termite_wake(state.handle(slot)), "termite_wake"),
        Op::Post {
            slot,
            tag,
            payload,
            bogus_length,
        } => {
            let handle = state.handle(slot);
            let status = match (payload, bogus_length) {
                (None, true) => unsafe { termite_post(handle, tag, ptr::null(), 3) },
                (None, false) => unsafe { termite_post(handle, tag, ptr::null(), 0) },
                (Some(bytes), _) => unsafe {
                    termite_post(handle, tag, bytes.as_ptr(), bytes.len())
                },
            };
            check(status, "termite_post");
        }
        Op::PostFromThread { slot, tag, count } => {
            let handle = state.handle(slot);
            std::thread::spawn(move || {
                for index in 0..count % 16 {
                    let payload = format!("{index}");
                    check(
                        unsafe { termite_post(handle, tag, payload.as_ptr(), payload.len()) },
                        "termite_post",
                    );
                    check(termite_wake(handle), "termite_wake");
                }
                // Owner-thread calls from another thread must fail cleanly.
                check(termite_draw(handle), "termite_draw");
                check(termite_close(handle), "termite_close");
            })
            .join()
            .expect("posting thread");
        }
        Op::WaitHandle { slot } => {
            let mut raw = 0_isize;
            check(
                unsafe { termite_wait_handle(state.handle(slot), &mut raw) },
                "termite_wait_handle",
            );
        }
        Op::NextDeadline { slot } => {
            let mut millis = 0_i64;
            check(
                unsafe { termite_next_deadline_ms(state.handle(slot), &mut millis) },
                "termite_next_deadline_ms",
            );
        }
        Op::Draw { slot } => check(termite_draw(state.handle(slot)), "termite_draw"),
        Op::Snapshot {
            slot,
            capacity,
            attributed,
        } => {
            let handle = state.handle(slot);
            let mut buffer = vec![0_u8; usize::from(capacity)];
            let mut required = 0;
            let output = if capacity == 0 {
                ptr::null_mut()
            } else {
                buffer.as_mut_ptr()
            };
            let status = unsafe {
                if attributed {
                    termite_snapshot_attributed(handle, output, buffer.len(), &mut required)
                } else {
                    termite_snapshot(handle, output, buffer.len(), &mut required)
                }
            };
            check(status, "termite_snapshot");
        }
        Op::LastError {
            slot,
            capacity,
            thread,
        } => {
            let handle = if thread { 0 } else { state.handle(slot) };
            let mut buffer = vec![0_u8; usize::from(capacity)];
            let mut required = 0;
            let output = if capacity == 0 {
                ptr::null_mut()
            } else {
                buffer.as_mut_ptr()
            };
            let status = unsafe { termite_last_error(handle, output, buffer.len(), &mut required) };
            check(status, "termite_last_error");
            if status == 0 && capacity != 0 && required != 0 {
                let detail = std::str::from_utf8(&buffer[..required]).expect("UTF-8 detail");
                assert!(detail.starts_with('{') && detail.ends_with('}'), "{detail}");
            }
        }
        Op::Queries => {
            let _ = termite_abi_version();
            let _ = termite_capabilities();
            let _ = termite_event_loop_features();
        }
    }
}

fuzz_target!(|ops: Vec<Op>| {
    let mut state = State {
        handles: Vec::new(),
    };
    for op in ops.into_iter().take(64) {
        run(&mut state, op);
    }
    for handle in state.handles {
        let _ = termite_close(handle);
    }
});
