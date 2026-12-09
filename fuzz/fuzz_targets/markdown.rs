//! Markdown parsing and rendering.
//!
//! The text is parsed whole and streamed in chunks (as an LLM response
//! arrives), rendered in a Markdown viewer at a width the first byte picks,
//! and every heading is revealed.
#![no_main]

use libfuzzer_sys::fuzz_target;
use serde_json::json;
use termite::{MarkdownDocument, MarkdownView, Node, Widget};

fuzz_target!(|data: &[u8]| {
    let Some((&shape, text)) = data.split_first() else {
        return;
    };
    let source = String::from_utf8_lossy(text);
    let columns = u16::from(shape & 0x3f) + 1;
    let rows = u16::from(shape >> 6) * 4 + 1;

    let mut document = MarkdownDocument::parse(&source);
    for heading in 0..document.headings().len() {
        document.reveal_heading(heading, columns);
    }
    let _ = document.attributed_text();

    // Stream the same text in chunks whose sizes come from the input bytes.
    let mut streamed = MarkdownDocument::parse("");
    let mut rest: &str = &source;
    let mut sizes = text.iter().map(|byte| usize::from(byte % 17) + 1);
    while !rest.is_empty() {
        let mut end = sizes.next().unwrap_or(rest.len()).min(rest.len());
        while !rest.is_char_boundary(end) {
            end += 1;
        }
        streamed.append(&rest[..end]);
        rest = &rest[end..];
    }
    streamed.finish();

    let mut session = termite_fuzz::headless(columns, rows + 2);
    let view = MarkdownView::new(streamed, rows);
    if session
        .submit(Node::widget(1, Widget::markdown(view)))
        .is_ok()
    {
        termite_fuzz::render(&mut session);
        for heading in 0..document.headings().len().min(8) {
            let _ = session.jump_markdown(1, heading);
        }
        termite_fuzz::render(&mut session);
    }

    // The scene-protocol viewer, with streaming appends.
    let mut session = termite_fuzz::headless(columns, rows + 2);
    termite_fuzz::execute(
        &mut session,
        json!({"op": "submit", "root": {"kind": "markdown_viewer", "key": 1, "rows": rows, "source": ""}}),
    );
    termite_fuzz::execute(
        &mut session,
        json!({"op": "append_markdown", "key": 1, "source": source}),
    );
    termite_fuzz::execute(&mut session, json!({"op": "finish_markdown", "key": 1}));
    termite_fuzz::render(&mut session);
});
