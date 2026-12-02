use termite::{
    Error, MarkdownDocument, MarkdownView, Node, Session, Size, TextTarget, Theme, ViewError,
    Widget,
};

const CORPUS: &[&str] = &[
    "# Overview\n\nIntro with **bold** and [docs](https://example.com/docs).\n\n## Second\n\ntail",
    "para one\nstill one\n\npara two\n===\n\n- a\n- b\n\n  continued\n- c\n\n1. x\n2. y\n\nafter",
    "> quote\nlazy\n\n```rust\nfn main() {}\n```\n\n    indented\n\n---\n\n| a | b |\n| - | - |\n| 1 | 2 |\n",
    "*em* ~~gone~~ `code` <span>raw</span>\n\n<div>\nblock\n</div>\n\n  - nested\n    - deeper\n\n# End #\n",
    "[ref] and [other][ref]\n\n[ref]: /target \"Title\"\n\ntext [ref]\n",
    "text\n\n[late]\n\n[late]: /late\n",
    "\tTabbed code\n\n   # spaced heading\n\nA  \nhard break\n\n***\n",
    "1) one\n\n   1) nested\n\n5. five\n6. six\n\n- [x] item\n",
    "| a |\n| - |\n|\ntext\n| b |\n| - |\n\nx | y\n--|--\n1 | 2\nlazy\n\npara\n- item\n---\n",
    "text\n    not code\n\n    code\n\n    more\n\n<!-- comment\n\nstill -->\n\n## [link](/a) heading\n",
];

fn assert_same(streamed: &MarkdownDocument, source: &str, context: &str) {
    let full = MarkdownDocument::parse(source);
    assert_eq!(
        streamed.attributed_text(),
        full.attributed_text(),
        "{context}"
    );
    assert_eq!(streamed.headings(), full.headings(), "{context}");
    assert_eq!(streamed.source(), source);
}

fn boundaries(source: &str) -> impl Iterator<Item = usize> + '_ {
    (0..=source.len()).filter(|index| source.is_char_boundary(*index))
}

#[test]
fn every_two_part_split_matches_a_complete_parse() {
    for source in CORPUS {
        for split in boundaries(source) {
            let mut document = MarkdownDocument::parse(&source[..split]);
            document.append(&source[split..]).unwrap();
            assert_same(&document, source, &format!("split {split} of {source:?}"));
        }
    }
}

#[test]
fn character_streams_match_a_complete_parse_after_every_write() {
    for source in CORPUS {
        let mut document = MarkdownDocument::parse("");
        let mut end = 0;
        for next in boundaries(source).skip(1) {
            document.append(&source[end..next]).unwrap();
            end = next;
            assert_same(
                &document,
                &source[..end],
                &format!("prefix {end} of {source:?}"),
            );
        }
    }
}

#[test]
fn stable_blocks_are_kept_until_a_reference_definition_appears() {
    // The block holding the last complete line stays open, so the first
    // paragraph is parsed again until a later complete line follows it.
    let heading = "# Overview\n\n".len();
    let mut document = MarkdownDocument::parse("# Overview\n\nfirst paragraph\n\n");
    assert_eq!(document.append("**bo"), Some(heading));
    assert_eq!(document.append("ld** and [later]\n\n"), Some(heading));
    assert_eq!(
        document.append("x\n"),
        Some("# Overview\n\nfirst paragraph\n\n".len())
    );
    assert_eq!(document.append("\n[later]: /url\n"), Some(0));
    assert_eq!(document.append("more\n"), Some(0));
    let target = TextTarget::Link("/url".into());
    assert!(
        document
            .text()
            .spans
            .iter()
            .any(|span| span.text == "later" && span.target.as_ref() == Some(&target))
    );
}

#[test]
fn a_finished_stream_rejects_later_fragments() {
    let mut document = MarkdownDocument::parse("a");
    assert!(!document.is_finished());
    assert!(document.finish());
    assert!(!document.finish());
    assert_eq!(document.append("b"), None);
    assert_eq!(document.source(), "a");
}

fn session(view: MarkdownView) -> Session {
    let mut session = Session::headless(Size::new(12, 3), Theme::default()).unwrap();
    session
        .submit(Node::column(
            0,
            vec![
                Node::widget(1, Widget::markdown(view)),
                Node::label(2, "plain"),
            ],
        ))
        .unwrap();
    session.draw().unwrap();
    session
}

fn source(session: &Session) -> String {
    match session.widget(1) {
        Some(Widget::Markdown(view)) => view.document().source().into(),
        _ => panic!("markdown viewer is not mounted"),
    }
}

#[test]
fn session_appends_reject_finished_streams_and_other_components() {
    let mut session = session(MarkdownView::new(MarkdownDocument::parse("a"), 2));
    assert_eq!(session.append_markdown(1, " b").unwrap(), 0);
    assert!(session.finish_markdown(1).unwrap());
    assert!(!session.finish_markdown(1).unwrap());
    assert!(matches!(
        session.append_markdown(1, "c"),
        Err(Error::InvalidView(ViewError::InvalidWidget(1)))
    ));
    for key in [2, 9] {
        assert!(matches!(
            session.append_markdown(key, "c"),
            Err(Error::InvalidView(ViewError::UnsupportedProperty(_)))
        ));
        assert!(matches!(
            session.finish_markdown(key),
            Err(Error::InvalidView(ViewError::UnsupportedProperty(_)))
        ));
    }
    assert_eq!(source(&session), "a b");
}

#[test]
fn keyed_resubmission_keeps_streamed_text_until_the_authored_source_changes() {
    let mut session = session(MarkdownView::new(MarkdownDocument::parse("a"), 2));
    session.append_markdown(1, "\n\nb").unwrap();
    let resubmit = |session: &mut Session, source: &str| {
        session
            .submit(Node::column(
                0,
                vec![Node::widget(
                    1,
                    Widget::markdown(MarkdownView::new(MarkdownDocument::parse(source), 2)),
                )],
            ))
            .unwrap();
    };
    resubmit(&mut session, "a");
    assert_eq!(source(&session), "a\n\nb");
    resubmit(&mut session, "z");
    assert_eq!(source(&session), "z");
    session.append_markdown(1, "!").unwrap();
    assert_eq!(source(&session), "z!");
}

#[test]
fn the_tail_anchor_releases_when_the_reader_scrolls_away_and_engages_at_the_end() {
    let view = MarkdownView::new(MarkdownDocument::parse("one\n\ntwo"), 2).with_tail_anchor(true);
    assert_eq!(view.tail_engaged(), Some(true));
    assert_eq!(
        MarkdownView::new(MarkdownDocument::parse(""), 1).tail_engaged(),
        None
    );
    let mut session = session(view);
    let state = |session: &Session| match session.widget(1) {
        Some(Widget::Markdown(view)) => (view.scroll(), view.tail_engaged()),
        _ => unreachable!(),
    };
    session.append_markdown(1, "\n\nthree\n\nfour").unwrap();
    session.draw().unwrap();
    assert_eq!(state(&session), (3, Some(true)));
    session.jump_markdown(1, 0).unwrap_err();
    session.append_markdown(1, "\n\n# Head\n\nfive").unwrap();
    session.draw().unwrap();
    assert_eq!(state(&session), (5, Some(true)));
    session.jump_markdown(1, 0).unwrap();
    session.draw().unwrap();
    assert_eq!(state(&session), (4, Some(false)));
    session.append_markdown(1, "\n\nsix").unwrap();
    session.draw().unwrap();
    assert_eq!(state(&session), (4, Some(false)));
}

#[test]
fn generated_streams_match_a_complete_parse() {
    const LINES: &[&str] = &[
        "",
        "para *em",
        "text**",
        "# head",
        "===",
        "---",
        "- item",
        "  - nested",
        "1. one",
        "   continued",
        "    code",
        "```",
        "~~~",
        "> quote",
        "| a | b |",
        "| - | - |",
        "|",
        "[x]: /x",
        "see [x] and [y](/y",
        ")",
        "<div>",
        "</div>",
        "<!--",
        "-->",
        "***",
        "\t- tab",
        "a  ",
        "\\",
        "`co",
        "de`",
        "~~st~~",
    ];
    let mut seed = 0x2545_f491_4f6c_dd1d_u64;
    let mut next = |bound: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % bound as u64) as usize
    };
    for _ in 0..600 {
        let lines = 1 + next(10);
        let source = (0..lines)
            .map(|_| LINES[next(LINES.len())])
            .collect::<Vec<_>>()
            .join("\n");
        let mut document = MarkdownDocument::parse("");
        let mut end = 0;
        while end < source.len() {
            let split = (end + 1 + next(8)).min(source.len());
            document.append(&source[end..split]).unwrap();
            end = split;
            assert_same(
                &document,
                &source[..end],
                &format!("prefix {end} of {source:?}"),
            );
        }
    }
}
