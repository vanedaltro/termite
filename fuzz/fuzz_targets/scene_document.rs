//! Scene JSON documents and operation sequences (`termite::document`).
//!
//! The input is newline-delimited requests, the format of the replay
//! fixtures that seed the corpus. Each line runs against one headless
//! session, so submits, updates, diffs, queries and draws interleave as a
//! binding would send them.
#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let text = String::from_utf8_lossy(data);
    let mut session = termite_fuzz::headless(40, 12);
    termite_fuzz::run_lines(&mut session, &text);
    termite_fuzz::render(&mut session);
    let _ = session.close();
});
