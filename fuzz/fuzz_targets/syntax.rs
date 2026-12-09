//! Syntax highlighting: the lexical editor and log profiles, regular
//! expression log rules, and Tree-sitter profiles with custom queries.
//!
//! The first byte picks the highlighter. For log rules the text before the
//! first newline is the pattern; for Tree-sitter profiles the text before
//! the first NUL byte is the highlight query.
#![no_main]

use libfuzzer_sys::fuzz_target;
use serde_json::json;

const GRAMMARS: &[&str] = &[
    "bash",
    "css",
    "go",
    "html",
    "java",
    "javascript",
    "json",
    "markdown",
    "python",
    "regex",
    "rust",
    "sql",
    "toml",
    "xml",
    "yaml",
];

fuzz_target!(|data: &[u8]| {
    let Some((&choice, text)) = data.split_first() else {
        return;
    };
    let text = String::from_utf8_lossy(text).into_owned();
    let mut session = termite_fuzz::headless(36, 10);
    match choice % 4 {
        0 => {
            let syntax = if choice & 4 == 0 { "rust" } else { "json" };
            termite_fuzz::execute(
                &mut session,
                json!({"op": "submit", "root": {"kind": "editor", "key": 1, "mode": "document",
                    "rows": 8, "value": text, "options": {"syntax": syntax, "soft_wrap": choice & 8 != 0}}}),
            );
        }
        1 => {
            let highlight = ["repr", "rust", "json"][usize::from(choice >> 2) % 3];
            termite_fuzz::execute(
                &mut session,
                json!({"op": "submit", "root": {"kind": "log", "key": 1, "rows": 8,
                    "markup": choice & 0x40 != 0, "highlight": highlight}}),
            );
            termite_fuzz::execute(
                &mut session,
                json!({"op": "write_log", "key": 1, "text": text}),
            );
        }
        2 => {
            let (pattern, body) = text.split_once('\n').unwrap_or((&text, ""));
            termite_fuzz::execute(
                &mut session,
                json!({"op": "submit", "root": {"kind": "log", "key": 1, "rows": 8, "highlight": "repr",
                    "highlight_rules": [{"pattern": pattern, "style": {"foreground": 258, "bold": true}},
                                        {"pattern": "[a-z]+", "style": {"foreground": 259}}]}}),
            );
            termite_fuzz::execute(
                &mut session,
                json!({"op": "write_log", "key": 1, "text": body}),
            );
        }
        _ => {
            let grammar = GRAMMARS[usize::from(choice >> 2) % GRAMMARS.len()];
            let (query, source) = match text.split_once('\0') {
                Some((query, source)) => (Some(query), source),
                None => (None, text.as_str()),
            };
            termite_fuzz::execute(
                &mut session,
                json!({"op": "define_syntax_profile", "name": "fuzz", "grammar": grammar,
                    "theme": "termite", "query": query}),
            );
            termite_fuzz::execute(
                &mut session,
                json!({"op": "submit", "root": {"kind": "editor", "key": 1, "mode": "document",
                    "rows": 8, "value": source, "options": {"syntax_profile": "fuzz"}}}),
            );
        }
    }
    termite_fuzz::render(&mut session);
});
