use std::time::{Duration, Instant};

use serde_json::{Value, json};
use termite::{
    CommandEntry, CommandMatchMode, Error, Event, Session, Size, Theme, document, fuzzy_match,
};

fn execute(session: &mut Session, request: Value) -> Result<Value, document::DocumentError> {
    document::execute(session, &request.to_string())
}

fn entry(id: &str, label: &str, action: u64) -> CommandEntry {
    CommandEntry {
        id: id.into(),
        label: label.into(),
        description: String::new(),
        available: true,
        action,
    }
}

fn session() -> Session {
    let mut session = Session::headless(Size::new(20, 4), Theme::default()).unwrap();
    session
        .set_command_providers(vec!["app".into(), "system".into()])
        .unwrap();
    session
}

#[test]
fn matcher_reproduces_pinned_scores_and_offsets() {
    // Pinned Textual 8.2.8 FuzzySearch.match values.
    assert_eq!(fuzzy_match("qt", "Quit"), Some((3.75, vec![0, 3])));
    assert_eq!(fuzzy_match("qt", "Theme"), None);
    assert_eq!(fuzzy_match("tq", "Quit"), None);
    assert_eq!(
        fuzzy_match("tq", "Toggle quiet mode"),
        Some((5.0, vec![0, 7]))
    );
    assert_eq!(fuzzy_match("sc", "Close screen"), Some((9.0, vec![6, 7])));
    assert_eq!(fuzzy_match("sc", "Save changes"), Some((5.0, vec![0, 5])));
    assert_eq!(fuzzy_match("TH", "Copy path"), Some((6.0, vec![7, 8])));
    let (open, offsets) = fuzzy_match("o r", "Open report").unwrap();
    assert_eq!(offsets, vec![0, 4, 5]);
    let (close, _) = fuzzy_match("o r", "Close report").unwrap();
    assert!(open > close);
    // An exact match doubles the substring score, other substrings gain half.
    assert_eq!(fuzzy_match("ab", "ab"), Some((12.0, vec![0, 1])));
    assert_eq!(fuzzy_match("ab", "xab"), Some((6.0, vec![1, 2])));
    assert_eq!(fuzzy_match("ab", "axbb"), Some((3.75, vec![0, 2])));
    assert_eq!(fuzzy_match("", "Quit"), None);
}

#[test]
fn matcher_offsets_count_characters_not_bytes() {
    assert_eq!(fuzzy_match("ét", "Café table"), Some((3.75, vec![3, 5])));
    assert_eq!(fuzzy_match("É", "café"), Some((3.0, vec![3])));
}

#[test]
fn matcher_stays_bounded_on_repetitive_labels() {
    let label = "a-".repeat(400);
    let started = Instant::now();
    let (_, offsets) = fuzzy_match("aaaaaaaaaaaa", &label).unwrap();
    assert!(started.elapsed() < Duration::from_secs(5));
    assert_eq!(offsets.len(), 12);
    // Every query character lands on a distinct word start in increasing order.
    assert!(offsets.windows(2).all(|pair| pair[0] + 2 <= pair[1]));
}

#[test]
fn rust_fuzzy_query_ranks_across_providers_and_keeps_ties_in_order() {
    let mut session = session();
    let query = session
        .begin_command_query_with("  sc ", CommandMatchMode::Fuzzy)
        .unwrap();
    assert_eq!(query.mode, CommandMatchMode::Fuzzy);
    assert_eq!(query.text, "  sc ");
    let app = vec![
        entry("save", "Save changes", 1),
        entry("close", "Close screen", 2),
        entry("keys", "Show keys", 3),
    ];
    let system = vec![entry("shot", "Screenshot", 4), entry("scroll", "Scroll", 5)];
    assert!(
        session
            .publish_commands(query.ticket, "system", system)
            .unwrap()
    );
    assert!(session.publish_commands(query.ticket, "app", app).unwrap());
    let ranked: Vec<_> = session
        .command_matches()
        .unwrap()
        .into_iter()
        .map(|row| (row.provider, row.entry.id, row.offsets.unwrap()))
        .collect();
    assert_eq!(
        ranked,
        vec![
            ("app".into(), "close".into(), vec![6, 7]),
            ("system".into(), "shot".into(), vec![0, 1]),
            ("system".into(), "scroll".into(), vec![0, 1]),
            ("app".into(), "save".into(), vec![0, 5]),
        ]
    );
    assert_eq!(
        session.invoke_command("app", "keys").unwrap(),
        None,
        "an excluded entry cannot be invoked"
    );
    assert_eq!(
        session.invoke_command("system", "scroll").unwrap(),
        Some(Event::Action(5))
    );
    assert!(session.command_matches().unwrap().is_empty());
}

#[test]
fn fuzzy_mode_matches_labels_only_and_empty_queries_discover_everything() {
    let mut session = session();
    let mut theme = entry("theme", "Theme", 1);
    theme.description = "qt".into();
    let query = session
        .begin_command_query_with("qt", CommandMatchMode::Fuzzy)
        .unwrap();
    session
        .publish_commands(
            query.ticket,
            "app",
            vec![theme.clone(), entry("quit", "Quit", 2)],
        )
        .unwrap();
    let ids: Vec<_> = session
        .command_matches()
        .unwrap()
        .into_iter()
        .map(|row| row.entry.id)
        .collect();
    assert_eq!(ids, ["quit"]);

    // The default terms mode searches descriptions and requires contiguous terms.
    let query = session.begin_command_query("qt").unwrap();
    assert_eq!(query.mode, CommandMatchMode::Terms);
    session
        .publish_commands(
            query.ticket,
            "app",
            vec![theme.clone(), entry("quit", "Quit", 2)],
        )
        .unwrap();
    let rows = session.command_matches().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].entry.id, "theme");
    assert_eq!(rows[0].offsets, None);

    let query = session
        .begin_command_query_with(" \t ", CommandMatchMode::Fuzzy)
        .unwrap();
    session
        .publish_commands(query.ticket, "system", vec![entry("shot", "Screenshot", 3)])
        .unwrap();
    session
        .publish_commands(query.ticket, "app", vec![theme, entry("quit", "Quit", 2)])
        .unwrap();
    let rows: Vec<_> = session
        .command_matches()
        .unwrap()
        .into_iter()
        .map(|row| (row.entry.id, row.offsets))
        .collect();
    assert_eq!(
        rows,
        vec![
            ("theme".into(), Some(vec![])),
            ("quit".into(), Some(vec![])),
            ("shot".into(), Some(vec![])),
        ]
    );
}

#[test]
fn fuzzy_queries_keep_entry_validation_and_stale_tickets() {
    let mut session = session();
    let stale = session
        .begin_command_query_with("qt", CommandMatchMode::Fuzzy)
        .unwrap();
    let active = session
        .begin_command_query_with("qt", CommandMatchMode::Fuzzy)
        .unwrap();
    assert!(
        !session
            .publish_commands(stale.ticket, "app", vec![entry("quit", "Quit", 1)])
            .unwrap()
    );
    assert!(matches!(
        session.publish_commands(active.ticket, "app", vec![entry("blank", " ", 1)]),
        Err(Error::InvalidCommand)
    ));
    assert!(matches!(
        session.publish_commands(
            active.ticket,
            "app",
            vec![entry("quit", "Quit", 1), entry("quit", "Quick", 2)]
        ),
        Err(Error::InvalidCommand)
    ));
    assert!(matches!(
        session.publish_commands(active.ticket, "other", vec![entry("quit", "Quit", 1)]),
        Err(Error::InvalidCommand)
    ));
    assert!(session.command_matches().unwrap().is_empty());
}

#[test]
fn document_replies_omit_mode_and_offsets_for_term_queries() {
    let mut session = session();
    let reply = execute(
        &mut session,
        json!({"op": "begin_command_query", "text": "quit"}),
    )
    .unwrap();
    assert_eq!(
        reply,
        json!({"ticket": 1, "text": "quit", "providers": ["app", "system"]})
    );
    let entries =
        json!([{"id": "quit", "label": "Quit", "description": "", "available": true, "action": 7}]);
    execute(
        &mut session,
        json!({"op": "publish_commands", "ticket": 1, "provider": "app", "entries": entries}),
    )
    .unwrap();
    assert_eq!(
        execute(&mut session, json!({"op": "command_matches"})).unwrap(),
        json!([{"provider": "app", "entry": entries[0]}])
    );
    let reply = execute(
        &mut session,
        json!({"op": "begin_command_query", "text": "quit", "mode": "terms"}),
    )
    .unwrap();
    assert!(reply.get("mode").is_none());
    let reply = execute(
        &mut session,
        json!({"op": "begin_command_query", "text": "qt", "mode": "fuzzy"}),
    )
    .unwrap();
    assert_eq!(reply["mode"], "fuzzy");
    execute(
        &mut session,
        json!({"op": "publish_commands", "ticket": 3, "provider": "app", "entries": entries}),
    )
    .unwrap();
    assert_eq!(
        execute(&mut session, json!({"op": "command_matches"})).unwrap(),
        json!([{"provider": "app", "entry": entries[0], "offsets": [0, 3]}])
    );
}

#[test]
fn document_rejects_unknown_match_modes() {
    let mut session = session();
    for mode in [json!("prefix"), json!("Fuzzy"), json!(1), json!(null)] {
        assert!(matches!(
            execute(
                &mut session,
                json!({"op": "begin_command_query", "text": "qt", "mode": mode}),
            ),
            Err(document::DocumentError::Syntax(_))
        ));
    }
    // A rejected request leaves no active query behind.
    assert!(
        !session
            .publish_commands(1, "app", vec![entry("quit", "Quit", 1)])
            .unwrap()
    );
}
