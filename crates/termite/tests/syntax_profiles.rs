//! Grammar-backed TextArea syntax profiles and their feature-free behavior.

use serde_json::{Value, json};
use termite::{
    Color, Error, Session, Size, SyntaxProfile, SyntaxTheme, Theme,
    document::{self, DocumentError},
    syntax_highlighting_available,
};

fn session() -> Session {
    Session::headless(Size::new(24, 4), Theme::default()).unwrap()
}

fn run(session: &mut Session, request: Value) -> Result<Value, DocumentError> {
    document::execute(session, &request.to_string())
}

fn editor(key: u64, value: &str, options: Value) -> Value {
    json!({"kind": "editor", "mode": "document", "key": key, "value": value, "rows": 1,
           "options": options})
}

fn submit(session: &mut Session, children: Vec<Value>) -> Result<Value, DocumentError> {
    run(
        session,
        json!({"op": "submit", "root": {"kind": "column", "key": 1, "children": children}}),
    )
}

/// The foreground at a cell of a fresh frame.
fn foreground(session: &mut Session, column: u16, row: u16) -> Color {
    session
        .draw()
        .unwrap()
        .cell(column, row)
        .unwrap()
        .style()
        .foreground
}

#[cfg(feature = "syntax")]
fn invalid_syntax(result: Result<impl std::fmt::Debug, Error>) -> String {
    match result {
        Err(Error::InvalidSyntax(problem)) => problem.message().to_owned(),
        other => panic!("expected an invalid syntax error, got {other:?}"),
    }
}

#[test]
fn legacy_lexical_syntax_is_unchanged() {
    let mut session = session();
    submit(
        &mut session,
        vec![editor(10, r#"{"k": true}"#, json!({"syntax": "json"}))],
    )
    .unwrap();
    assert_eq!(foreground(&mut session, 1, 0), Color::Indexed(2));
    assert_eq!(foreground(&mut session, 6, 0), Color::Indexed(5));
    assert_eq!(
        syntax_highlighting_available(),
        session.syntax_catalog().unwrap().available
    );
}

#[cfg(not(feature = "syntax"))]
mod feature_free {
    use super::*;

    #[test]
    fn catalog_reports_unavailable_and_mutations_are_unsupported() {
        let mut session = session();
        let catalog = session.syntax_catalog().unwrap();
        assert!(!catalog.available);
        assert!(catalog.grammars.is_empty() && catalog.themes.is_empty());
        assert_eq!(
            run(&mut session, json!({"op": "syntax_catalog"})).unwrap(),
            json!({"available": false, "grammars": [], "themes": [], "profiles": []})
        );
        assert!(matches!(
            session.define_syntax_theme("t", SyntaxTheme::new()),
            Err(Error::UnsupportedOperation(_))
        ));
        assert!(matches!(
            session.define_syntax_profile("p", SyntaxProfile::new("json", "termite")),
            Err(Error::UnsupportedOperation(_))
        ));
        assert!(matches!(
            session.remove_syntax_profile("p"),
            Err(Error::UnsupportedOperation(_))
        ));
        assert!(matches!(
            session.remove_syntax_grammar("json"),
            Err(Error::UnsupportedOperation(_))
        ));
    }

    #[test]
    fn selecting_a_profile_is_rejected_and_keeps_the_previous_view() {
        let mut session = session();
        submit(&mut session, vec![editor(10, "plain", json!({}))]).unwrap();
        let error = submit(
            &mut session,
            vec![editor(10, "plain", json!({"syntax_profile": "json"}))],
        )
        .unwrap_err();
        assert!(matches!(
            error,
            DocumentError::Runtime(Error::UnsupportedOperation(_))
        ));
        assert_eq!(session.draw().unwrap().cell(0, 0).unwrap().symbol(), "p");
    }
}

#[cfg(feature = "syntax")]
mod enabled {
    use super::*;
    use termite::SyntaxStyle;

    fn theme(color: u8) -> SyntaxTheme {
        SyntaxTheme::new()
            .style(
                "string",
                SyntaxStyle::new()
                    .foreground(Color::Indexed(color))
                    .italic(true),
            )
            .style(
                "variable",
                SyntaxStyle::new().foreground(Color::Indexed(color)),
            )
    }

    fn mounted(session: &mut Session) {
        session.define_syntax_theme("one", theme(2)).unwrap();
        session
            .define_syntax_profile(
                "strings",
                SyntaxProfile::new("json", "one").query("(string) @string"),
            )
            .unwrap();
        submit(
            session,
            vec![editor(10, r#"["a"]"#, json!({"syntax_profile": "strings"}))],
        )
        .unwrap();
        assert_eq!(foreground(session, 1, 0), Color::Indexed(2));
    }

    #[test]
    fn packaged_catalog_lists_every_grammar_and_the_packaged_theme() {
        let catalog = session().syntax_catalog().unwrap();
        assert!(catalog.available);
        let names: Vec<_> = catalog.grammars.iter().map(|g| g.name.as_str()).collect();
        assert_eq!(
            names,
            [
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
                "yaml"
            ]
        );
        assert!(
            catalog
                .grammars
                .iter()
                .all(|g| g.packaged && g.packaged_query && (14..=15).contains(&g.abi))
        );
        assert_eq!(catalog.themes, ["termite"]);
        assert!(catalog.profiles.is_empty());
        // Every packaged query compiles against its grammar.
        let mut session = session();
        for grammar in &catalog.grammars {
            session
                .define_syntax_profile(&grammar.name, SyntaxProfile::new(&grammar.name, "termite"))
                .unwrap();
        }
    }

    #[test]
    fn invalid_query_and_unknown_names_leave_the_previous_profile_in_use() {
        let mut session = session();
        mounted(&mut session);
        let message = invalid_syntax(session.define_syntax_profile(
            "strings",
            SyntaxProfile::new("json", "one").query("(no_such_node) @x"),
        ));
        assert!(message.contains("strings"), "{message}");
        invalid_syntax(session.define_syntax_profile(
            "strings",
            SyntaxProfile::new("json", "one").query("(string"),
        ));
        invalid_syntax(
            session.define_syntax_profile("strings", SyntaxProfile::new("missing", "one")),
        );
        invalid_syntax(
            session.define_syntax_profile("strings", SyntaxProfile::new("json", "missing")),
        );
        invalid_syntax(
            session.define_syntax_profile("bad name", SyntaxProfile::new("json", "one")),
        );
        invalid_syntax(session.define_syntax_theme("", SyntaxTheme::new()));
        invalid_syntax(session.define_syntax_theme(
            "two",
            SyntaxTheme::new().style("bad capture", SyntaxStyle::new()),
        ));
        assert_eq!(foreground(&mut session, 1, 0), Color::Indexed(2));
        let catalog = session.syntax_catalog().unwrap();
        assert_eq!(catalog.profiles, ["strings"]);
        assert_eq!(catalog.themes, ["one", "termite"]);
    }

    /// Found by the `scene_document` fuzzer: tree-sitter leaked memory for a
    /// captured pattern behind an unknown field name. Termite rejects the
    /// field before compiling, with tree-sitter's own error.
    #[test]
    fn an_unknown_field_name_with_a_capture_is_rejected() {
        let mut session = session();
        mounted(&mut session);
        let message = invalid_syntax(session.define_syntax_profile(
            "strings",
            SyntaxProfile::new("json", "one").query("(pair) @pair\n(pair valum: (string) @string)"),
        ));
        assert_eq!(
            message,
            "profile \"strings\": Query error at 2:7. Invalid field name \"valum\""
        );
        let error = run(
            &mut session,
            json!({"op": "define_syntax_profile", "name": "strings", "grammar": "json",
                   "theme": "one", "query": "(pair valum: (string) @string)"}),
        )
        .unwrap_err();
        assert!(matches!(
            error,
            DocumentError::Runtime(Error::InvalidSyntax(_))
        ));
        assert_eq!(foreground(&mut session, 1, 0), Color::Indexed(2));
        session
            .define_syntax_profile(
                "strings",
                SyntaxProfile::new("json", "one").query("(pair value: (string) @string)"),
            )
            .unwrap();
    }

    #[test]
    fn unknown_profile_in_a_scene_keeps_the_previous_view() {
        let mut session = session();
        mounted(&mut session);
        let error = submit(
            &mut session,
            vec![editor(10, r#"["a"]"#, json!({"syntax_profile": "missing"}))],
        )
        .unwrap_err();
        assert!(matches!(
            error,
            DocumentError::Runtime(Error::InvalidSyntax(_))
        ));
        let error = submit(
            &mut session,
            vec![editor(
                10,
                "x",
                json!({"syntax_profile": "strings", "syntax": "json"}),
            )],
        )
        .unwrap_err();
        assert!(
            matches!(error, DocumentError::Runtime(Error::InvalidView(_))),
            "{error}"
        );
        assert_eq!(foreground(&mut session, 1, 0), Color::Indexed(2));
    }

    #[test]
    fn removal_is_rejected_while_referenced() {
        let mut session = session();
        mounted(&mut session);
        invalid_syntax(session.remove_syntax_profile("strings"));
        invalid_syntax(session.remove_syntax_theme("one"));
        invalid_syntax(session.remove_syntax_grammar("json"));
        invalid_syntax(session.remove_syntax_profile("missing"));
        assert_eq!(foreground(&mut session, 1, 0), Color::Indexed(2));
        // A profile selected by a suspended screen is still referenced.
        session
            .push_screen(
                "next",
                termite::ScreenKind::Screen,
                termite::Node::label(20, "next"),
            )
            .unwrap();
        invalid_syntax(session.remove_syntax_profile("strings"));
        session.pop_screen(None).unwrap();
        submit(&mut session, vec![editor(10, r#"["a"]"#, json!({}))]).unwrap();
        session.remove_syntax_profile("strings").unwrap();
        session.remove_syntax_theme("one").unwrap();
        assert!(session.syntax_catalog().unwrap().profiles.is_empty());
    }

    #[test]
    fn inactive_modes_keep_their_profiles_referenced() {
        let mut session = session();
        mounted(&mut session);
        // A mode may only select installed profiles.
        let column = |profile| {
            json!({"kind": "column", "key": 1,
                   "children": [editor(30, "[1]", json!({"syntax_profile": profile}))]})
        };
        let error = run(
            &mut session,
            json!({"op": "add_screen_mode", "name": "bad", "root": column("missing")}),
        )
        .unwrap_err();
        assert!(matches!(
            error,
            DocumentError::Runtime(Error::InvalidSyntax(_))
        ));
        session
            .define_syntax_profile(
                "numbers",
                SyntaxProfile::new("json", "one").query("(number) @string"),
            )
            .unwrap();
        // A mode that was never shown still references its profile.
        run(
            &mut session,
            json!({"op": "add_screen_mode", "name": "other", "root": column("numbers")}),
        )
        .unwrap();
        invalid_syntax(session.remove_syntax_profile("numbers"));
        // The default mode's editor stays referenced after switching away.
        session.switch_screen_mode("other").unwrap();
        assert_eq!(foreground(&mut session, 1, 0), Color::Indexed(2));
        invalid_syntax(session.remove_syntax_profile("strings"));
        session.switch_screen_mode("default").unwrap();
        session.remove_screen_mode("other").unwrap();
        session.remove_syntax_profile("numbers").unwrap();
        invalid_syntax(session.remove_syntax_profile("strings"));
    }

    /// A parser entry point whose language reports an unsupported ABI.
    unsafe extern "C" fn unsupported_abi() -> *const () {
        // A generated language struct starts with its ABI version. Version 9
        // predates every ABI the runtime accepts. The other fields stay zero.
        #[repr(C)]
        #[allow(dead_code)]
        struct Language {
            abi_version: u32,
            rest: [u64; 64],
        }
        static LANGUAGE: Language = Language {
            abi_version: 9,
            rest: [0; 64],
        };
        (&raw const LANGUAGE).cast()
    }

    #[test]
    fn grammar_with_an_unsupported_parser_abi_is_rejected() {
        let mut session = session();
        let language = unsafe { termite::SyntaxLanguageFn::from_raw(unsupported_abi) };
        let message = invalid_syntax(session.register_syntax_grammar("old", language));
        assert!(message.contains("\"old\""), "{message}");
        let catalog = session.syntax_catalog().unwrap();
        assert!(catalog.grammars.iter().all(|grammar| grammar.name != "old"));
    }

    #[test]
    fn markdown_heading_at_the_end_of_the_text_is_styled() {
        // Like pinned Textual, the parser sees a terminated last line, so a
        // heading without a trailing newline is a heading, not an error.
        let mut session = session();
        session
            .define_syntax_profile("md", SyntaxProfile::new("markdown", "termite"))
            .unwrap();
        submit(
            &mut session,
            vec![
                editor(
                    10,
                    "# Title",
                    json!({"syntax_profile": "md", "read_only": true}),
                ),
                json!({"kind": "editor", "mode": "document", "key": 11, "value": "# Title\n",
                       "rows": 2, "options": {"syntax_profile": "md", "read_only": true}}),
            ],
        )
        .unwrap();
        let frame = session.draw().unwrap();
        for row in [0, 1] {
            let marker = frame.cell(0, row).unwrap();
            let text = frame.cell(2, row).unwrap();
            assert_eq!((marker.symbol(), text.symbol()), ("#", "T"));
            assert!(marker.style().bold && text.style().bold, "row {row}");
        }
    }

    #[test]
    fn caller_grammar_registration_lifetime_and_replacement() {
        let mut session = session();
        invalid_syntax(session.register_syntax_grammar("json", tree_sitter_powershell::LANGUAGE));
        invalid_syntax(session.register_syntax_grammar("", tree_sitter_powershell::LANGUAGE));
        session
            .register_syntax_grammar("pwsh", tree_sitter_powershell::LANGUAGE)
            .unwrap();
        let catalog = session.syntax_catalog().unwrap();
        let pwsh = catalog.grammars.iter().find(|g| g.name == "pwsh").unwrap();
        assert!(!pwsh.packaged && !pwsh.packaged_query);
        // A caller grammar has no packaged query.
        invalid_syntax(session.define_syntax_profile("p", SyntaxProfile::new("pwsh", "termite")));
        session.define_syntax_theme("one", theme(3)).unwrap();
        session
            .define_syntax_profile(
                "p",
                SyntaxProfile::new("pwsh", "one").query("(variable) @variable"),
            )
            .unwrap();
        submit(
            &mut session,
            vec![editor(10, "$name = 1", json!({"syntax_profile": "p"}))],
        )
        .unwrap();
        assert_eq!(foreground(&mut session, 0, 0), Color::Indexed(3));
        assert_eq!(foreground(&mut session, 7, 0), Color::BrightWhite);
        // Replacing the grammar recompiles its profiles' queries first.
        session
            .register_syntax_grammar("pwsh", tree_sitter_powershell::LANGUAGE)
            .unwrap();
        assert_eq!(foreground(&mut session, 0, 0), Color::Indexed(3));
        // A replacement that would break a dependent query is rejected.
        let message =
            invalid_syntax(session.register_syntax_grammar("pwsh", tree_sitter_json::LANGUAGE));
        assert!(message.contains("\"p\""), "{message}");
        assert_eq!(foreground(&mut session, 0, 0), Color::Indexed(3));
        session
            .define_syntax_profile(
                "q",
                SyntaxProfile::new("pwsh", "one").query("(variable) @variable"),
            )
            .unwrap();
        invalid_syntax(session.remove_syntax_grammar("pwsh"));
        session.remove_syntax_profile("q").unwrap();
        submit(&mut session, vec![editor(10, "$name = 1", json!({}))]).unwrap();
        session.remove_syntax_profile("p").unwrap();
        session.remove_syntax_grammar("pwsh").unwrap();
        invalid_syntax(session.remove_syntax_grammar("pwsh"));
    }

    #[test]
    fn theme_updates_and_profile_switches_repaint() {
        let mut session = session();
        mounted(&mut session);
        session.define_syntax_theme("one", theme(4)).unwrap();
        assert_eq!(foreground(&mut session, 1, 0), Color::Indexed(4));
        session
            .define_syntax_profile(
                "brackets",
                SyntaxProfile::new("json", "one").query("\"[\" @string"),
            )
            .unwrap();
        submit(
            &mut session,
            vec![editor(
                10,
                r#"["a"]"#,
                json!({"syntax_profile": "brackets"}),
            )],
        )
        .unwrap();
        assert_eq!(foreground(&mut session, 0, 0), Color::Indexed(4));
        assert_eq!(foreground(&mut session, 1, 0), Color::BrightWhite);
    }
}
