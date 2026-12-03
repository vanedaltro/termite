//! A request console for a fictional observatory telemetry API: a request
//! bar, a collection tree, request headers with a completing key field, and a
//! line-numbered JSON response.
//!
//! Run with `cargo run -p termite-tui --example requests`. Nothing is sent
//! over the network; the response is a fixed document. Escape exits; `--svg`
//! prints a scripted frame as SVG.

use std::{collections::BTreeMap, time::Duration};
use termite::{
    AttributedRichText, BindingScope, Choice, ChoiceItem, ChoiceKind, ChromeTextStyle, Color,
    EditMode, Editor, EditorSyntax, Error, Event, FieldCompletion, FooterHintStyles, FooterOptions,
    FooterRunStyle, GradientStop, InputModes, InteractionInput, KeyBinding, KeyPhase, KeySymbol,
    Modifiers, Node, Notification, Pane, PaneMode, ProgressBar, RichText, SelectPresentation,
    Session, Shortcut, Size, TabTrack, Table, TableColumn, TableCursorPriority, TableCursorStyle,
    TableOptions, TableRow, TableRowStyles, TableSelection, TextSpan, TextStyle, Theme, Tree,
    TreeChildren, TreeEntry, Widget,
};

const CSS: &str = "
    #console { background: #0a1020; padding: 1 2 0 2; }
    #titlebar { height: 1; margin-bottom: 1; }
    #title { width: 1fr; }
    #user { width: auto; color: #8298b8; }
    #bar { height: 1; margin-bottom: 1; }
    #method { width: 12; background: #1d3b3a; color: #67e8c0; }
    #url { width: 1fr; background: #14233d; color: #e6eefb; padding: 0 1; }
    #progress { width: 12; background: #14233d; padding: 0 1; }
    #send { width: 8; background: #b7a4ff; color: #101b30; bold: true; content-align: center middle; }
    #send:focus { background: #d4c9ff; }
    #body { height: 1fr; }
    .panel {
        border: round #3d5680; border-title-color: #8298b8; padding: 0 1;
        border-subtitle-color: #8298b8;
    }
    .panel:focus-within { border: round #b7a4ff; border-title-color: #e6eefb; border-title-style: bold; }
    #collection { width: 36; margin-right: 1; border-title-align: right; border-subtitle-align: left; }
    #tree { height: 1fr; color: #e6eefb; }
    #description { height: 1; color: #8298b8; border-top: solid #3d5680; height: 2; padding-top: 0; }
    #right { width: 1fr; }
    #request { height: 15; border-title-align: right; }
    #response { height: 1fr; border-title-align: right; border-subtitle-align: right; }
    .tabs { color: #8298b8; height: 1fr; }
    #headers { height: 5; margin-top: 1; }
    #entry { height: 1; margin-top: 1; }
    #key { width: 1fr; background: #14233d; color: #e6eefb; margin-right: 2; suggestion-color: #8298b8; }
    #value { width: 1fr; background: #14233d; color: #e6eefb; margin-right: 2; placeholder-color: #5c6f8f; }
    #add { width: 7; background: #67e8c0; color: #101b30; bold: true; content-align: center middle; }
    #suggestions { width: 1fr; height: auto; margin-right: 2; }
    #suggestions-pad { width: 1fr; margin-right: 2; }
    #suggestions-gap { width: 7; }
    .suggestion { height: 1; background: #1a2b48; color: #adc4e5; padding: 0 1; }
    .suggestion-active { background: #3b3466; color: #e6eefb; bold: true; }
    #json { height: 1fr; margin-top: 1; background: #0a1020; color: #e6eefb; gutter-color: #5c6f8f; }
    #status { height: 1; }
    #mode { width: 8; background: #b7a4ff; color: #101b30; content-align: center middle; }
    #status-gap { width: 1fr; }
    #position { width: auto; color: #8298b8; margin-right: 2; }
    #readonly { width: auto; background: #ffc978; color: #101b30; padding: 0 1; margin-right: 2; }
    #format { width: 10; background: #1a2b48; color: #e6eefb; margin-right: 2; }
    #wrap { width: 10; background: #1a2b48; color: #e6eefb; }
    #footer { height: 1; background: #0a1020; }
";

const METHOD: u64 = 10;
const URL: u64 = 11;
const SEND: u64 = 13;
const TREE: u64 = 20;
const HEADERS: u64 = 40;
const KEY: u64 = 42;
const VALUE: u64 = 43;
const ADD: u64 = 44;
const SUGGESTIONS: u64 = 45;
const JSON: u64 = 60;
const POSITION: u64 = 63;
const QUIT: u64 = 1;
const COMMANDS: u64 = 2;

const GREEN: Color = Color::Rgb(103, 232, 192);
const SELECTED: TextStyle = TextStyle {
    foreground: Some(Color::Rgb(230, 238, 251)),
    background: Some(Color::Rgb(29, 59, 58)),
    bold: None,
};

/// Header names offered by the key field, in the order they are suggested.
const HEADER_NAMES: [&str; 8] = [
    "Accept",
    "Accept-Encoding",
    "Authorization",
    "Cache-Control",
    "Content-Type",
    "X-Station-Id",
    "X-Stream-Window",
    "X-Trace-Id",
];

const RESPONSE: &str = r#"{
  "station": "north",
  "reading": 7,
  "band_ghz": 1.42,
  "gain_db": 12,
  "status": "calibrated",
  "updated": "2026-03-14T09:41:07Z"
}"#;

/// Request methods with their display colors.
fn method_color(method: &str) -> &'static str {
    match method {
        "GET" => "#67e8c0",
        "POST" => "#b7a4ff",
        "PUT" => "#81b8ff",
        _ => "#ff808c",
    }
}

fn styled(source: &str) -> AttributedRichText {
    AttributedRichText::from_markup(source).expect("valid console markup")
}

fn markup(key: u64, source: &str) -> Node {
    Node::rich_text(
        key,
        RichText::from_markup(source).expect("valid console markup"),
    )
}

/// The collection: requests, optionally inside folders.
enum Item {
    Request(&'static str, &'static str),
    Folder(&'static str, Vec<Item>),
}

fn collection() -> Vec<Item> {
    use Item::{Folder, Request};
    vec![
        Request("GET", "ping"),
        Request("GET", "server time"),
        Request("POST", "echo"),
        Folder(
            "stations/",
            vec![
                Request("GET", "list stations"),
                Request("GET", "get station"),
                Request("POST", "register station"),
                Folder(
                    "readings/",
                    vec![
                        Request("GET", "latest reading"),
                        Request("GET", "readings by window"),
                        Request("PUT", "update reading"),
                        Request("DEL", "delete reading"),
                    ],
                ),
            ],
        ),
        Folder(
            "beacons/",
            vec![
                Request("GET", "list beacons"),
                Request("GET", "beacon schedule"),
            ],
        ),
        Folder(
            "archive/",
            vec![
                Request("GET", "search spectra"),
                Request("POST", "request export"),
            ],
        ),
    ]
}

/// The request open in the editor; its tree row keeps a highlight.
const OPEN_REQUEST: &str = "update reading";

/// Build tree entries with styled labels, numbering keys in display order.
/// Returns the keys of folders in that order too, for the scripted expansion.
fn tree() -> (Tree, Vec<usize>, usize) {
    fn build(
        items: &[Item],
        next: &mut u64,
        labels: &mut Vec<(u64, AttributedRichText)>,
        folders: &mut Vec<usize>,
        open: &mut usize,
    ) -> Vec<TreeEntry> {
        items
            .iter()
            .map(|item| {
                let key = *next;
                let index = (key - TREE - 1) as usize;
                *next += 1;
                match item {
                    Item::Request(method, name) => {
                        let source = if *name == OPEN_REQUEST {
                            *open = index;
                            format!(
                                "[bg=#1d3b3a][fg={}][bold]{method:<5}[/][/][fg=#e6eefb][bold]{name}[/][/] [/]",
                                method_color(method)
                            )
                        } else {
                            format!("[fg={}]{method:<5}[/]{name}", method_color(method))
                        };
                        labels.push((key, styled(&source)));
                        TreeEntry {
                            key,
                            label: format!("{method} {name}"),
                            children: TreeChildren::Leaf,
                        }
                    }
                    Item::Folder(name, children) => {
                        folders.push(index);
                        labels.push((key, styled(&format!("[fg=#adc4e5][bold]{name}[/][/]"))));
                        let children = build(children, next, labels, folders, open);
                        TreeEntry {
                            key,
                            label: (*name).into(),
                            children: TreeChildren::Branch(children),
                        }
                    }
                }
            })
            .collect()
    }
    let (mut next, mut labels, mut folders, mut open) = (TREE + 1, Vec::new(), Vec::new(), 0);
    let entries = build(
        &collection(),
        &mut next,
        &mut labels,
        &mut folders,
        &mut open,
    );
    let mut tree = Tree::new(entries, 24);
    for (key, label) in labels {
        tree = tree.with_styled_label(key, label);
    }
    (tree, folders, open)
}

fn request_bar() -> Node {
    let methods = ["GET", "POST", "PUT", "DELETE"];
    let items = methods
        .iter()
        .enumerate()
        .map(|(index, method)| ChoiceItem::new(index as u64 + 1, *method))
        .collect();
    let mut method = Choice::new(ChoiceKind::Select, items, 4)
        .with_presentation(SelectPresentation::Floating)
        .initially_selected([3]);
    for (index, name) in methods.iter().enumerate() {
        method = method.with_styled_label(
            index as u64 + 1,
            styled(&format!("[fg={}][bold]{name}[/][/]", method_color(name))),
        );
    }
    let url = Editor::new(
        EditMode::Field,
        "https://telemetry.example.org/v2/stations/north/readings/7",
    );
    let progress = ProgressBar::new(100.0, Some(100.0))
        .with_gradient(GradientStop::even(&[
            Color::Rgb(103, 232, 192),
            Color::Rgb(183, 164, 255),
        ]))
        .with_slots(true, false, false);
    Node::row(
        3,
        vec![
            Node::widget(METHOD, Widget::Choice(method)).identified("method"),
            Node::widget(URL, Widget::editor(url, 1)).identified("url"),
            Node::progress_bar(12, progress).identified("progress"),
            Node::button(SEND, "Send", SEND).identified("send"),
        ],
    )
    .identified("bar")
}

fn headers_table() -> Node {
    let columns = vec![
        TableColumn {
            key: 1,
            header: "Name".into(),
            width: 20,
            footer: None,
        },
        TableColumn {
            key: 2,
            header: "Value".into(),
            width: 52,
            footer: None,
        },
    ];
    let rows = [
        ("Content-Type", "application/json"),
        ("Accept", "application/json"),
        ("Authorization", "Bearer ••••••••••••"),
        ("Cache-Control", "no-cache"),
    ]
    .iter()
    .enumerate()
    .map(|(index, (name, value))| TableRow {
        key: index as u64 + 1,
        cells: BTreeMap::from([(1, (*name).into()), (2, (*value).into())]),
    })
    .collect();
    let table = Table::new(
        columns,
        rows,
        TableOptions {
            height: 4,
            header: false,
            selection: TableSelection::Row,
            ..TableOptions::default()
        },
    )
    // The first row keeps the selection colors while focus is elsewhere.
    .with_styled_cells(BTreeMap::from([
        (
            (1, 1),
            vec![TextSpan::plain(format!("{:<20}", "Content-Type")).styled(SELECTED)],
        ),
        (
            (1, 2),
            vec![TextSpan::plain(format!("{:<52}", "application/json")).styled(SELECTED)],
        ),
    ]))
    .with_row_styles(TableRowStyles {
        even: TextStyle {
            foreground: Some(Color::Rgb(230, 238, 251)),
            background: Some(Color::Rgb(26, 43, 72)),
            ..TextStyle::default()
        },
        odd: TextStyle {
            foreground: Some(Color::Rgb(230, 238, 251)),
            background: Some(Color::Rgb(20, 35, 61)),
            ..TextStyle::default()
        },
        pinned: TextStyle::default(),
    })
    .with_cursor_style(TableCursorStyle {
        style: TextStyle {
            foreground: Some(Color::Rgb(16, 27, 48)),
            background: Some(GREEN),
            bold: Some(true),
        },
        foreground_priority: TableCursorPriority::Cursor,
        background_priority: TableCursorPriority::Cursor,
    });
    Node::widget(HEADERS, Widget::table(table)).identified("headers")
}

/// Header names that extend what the key field holds, for the dropdown.
fn matches(value: &str) -> Vec<&'static str> {
    if value.is_empty() {
        return Vec::new();
    }
    HEADER_NAMES
        .iter()
        .copied()
        .filter(|name| {
            name.len() > value.len() && name.to_lowercase().starts_with(&value.to_lowercase())
        })
        .take(3)
        .collect()
}

fn suggestion_list(value: &str) -> Node {
    let rows = matches(value)
        .into_iter()
        .enumerate()
        .map(|(index, name)| {
            let row = Node::label(SUGGESTIONS + 1 + index as u64, name).class("suggestion");
            if index == 0 {
                row.class("suggestion-active")
            } else {
                row
            }
        })
        .collect();
    Node::row(
        70,
        vec![
            Node::column(SUGGESTIONS, rows).identified("suggestions"),
            Node::label(71, "").identified("suggestions-pad"),
            Node::label(72, "").identified("suggestions-gap"),
        ],
    )
}

fn pane(label: &str, node: Node) -> Pane {
    Pane {
        label: label.into(),
        node,
    }
}

fn request_panel(key_value: &str) -> Node {
    let mut key = Editor::new(EditMode::Field, key_value);
    key.set_completion(Some(FieldCompletion {
        case_sensitive: false,
        ..FieldCompletion::new(1)
    }))
    .expect("a plain field accepts completion");
    let mut value = Editor::new(EditMode::Field, "");
    value.placeholder = "Value".into();
    let headers = Node::column(
        30,
        vec![
            headers_table(),
            Node::row(
                41,
                vec![
                    Node::widget(KEY, Widget::editor(key, 1)).identified("key"),
                    Node::widget(VALUE, Widget::editor(value, 1)).identified("value"),
                    Node::button(ADD, "Add", ADD).identified("add"),
                ],
            )
            .identified("entry"),
            suggestion_list(key_value),
        ],
    );
    let quiet = |key: u64, text: &str| Node::label(key, text).class("caption");
    let tabs = Node::panes(
        31,
        PaneMode::Tabs,
        vec![
            pane("Headers", headers),
            pane("Body", quiet(32, "The request body is empty.")),
            pane("Query", quiet(33, "window=0941  limit=1")),
            pane("Auth", quiet(34, "Bearer token from the session store.")),
            pane("Info", quiet(35, "Updates one stored reading.")),
            pane("Options", quiet(36, "Timeout 5 s, follow redirects.")),
        ],
        Some(30),
    )
    .with_tab_track(TabTrack::default())
    .class("tabs");
    Node::column(29, vec![tabs])
        .identified("request")
        .class("panel")
        .with_attributed_border_title(styled(" [bold]Request[/] "))
}

fn response_editor() -> Editor {
    let mut json = Editor::new(EditMode::Document, RESPONSE);
    json.read_only = true;
    json.line_numbers = true;
    json.syntax = Some(EditorSyntax::Json);
    json.set_cursor_decorations(
        Some(TextStyle {
            background: Some(Color::Rgb(20, 35, 61)),
            ..TextStyle::default()
        }),
        None,
    )
    .expect("a plain document accepts cursor decorations");
    // Put the caret on the opening quote of the second line.
    let caret = RESPONSE.find("\"station\"").expect("caret anchor");
    for _ in RESPONSE[caret..].chars() {
        json.handle_input(&key(KeySymbol::Left));
    }
    json
}

/// The caret position as `line:column`, both counted from one.
fn position(text: &str, cursor: usize) -> String {
    let before = &text[..cursor.min(text.len())];
    let line = before.matches('\n').count() + 1;
    let column = before.rsplit('\n').next().unwrap_or("").chars().count() + 1;
    format!("{line}:{column}")
}

fn response_panel() -> Node {
    let json = response_editor();
    let caret = position(json.value(), json.cursor());
    let formats = ["JSON", "Text", "Hex"]
        .iter()
        .enumerate()
        .map(|(index, name)| ChoiceItem::new(index as u64 + 1, *name))
        .collect();
    let format = Choice::new(ChoiceKind::Select, formats, 3)
        .with_presentation(SelectPresentation::Floating)
        .initially_selected([1]);
    let wrap = Choice::new(ChoiceKind::Checkbox, vec![ChoiceItem::new(1, "Wrap")], 1)
        .initially_selected([1]);
    let status = Node::row(
        61,
        vec![
            Node::label(62, "Visual").identified("mode"),
            Node::label(64, "").identified("status-gap"),
            Node::label(POSITION, caret).identified("position"),
            Node::label(65, "read-only").identified("readonly"),
            Node::widget(66, Widget::Choice(format)).identified("format"),
            Node::widget(67, Widget::Choice(wrap)).identified("wrap"),
        ],
    )
    .identified("status");
    let body = Node::column(
        51,
        vec![
            Node::widget(JSON, Widget::editor(json, 10)).identified("json"),
            status,
        ],
    );
    let quiet = |key: u64, text: &str| Node::label(key, text).class("caption");
    let tabs = Node::panes(
        52,
        PaneMode::Tabs,
        vec![
            pane("Body", body),
            pane("Headers", quiet(53, "content-type: application/json")),
            pane("Cookies", quiet(54, "No cookies were set.")),
            pane(
                "Trace",
                quiet(55, "DNS 4 ms, connect 31 ms, first byte 330 ms"),
            ),
        ],
        Some(51),
    )
    .with_tab_track(TabTrack::default())
    .class("tabs");
    Node::column(50, vec![tabs])
        .identified("response")
        .class("panel")
        .with_attributed_border_title(styled(
            " Response [bg=#1d3b3a][fg=#67e8c0][bold] 200 OK [/][/][/] ",
        ))
        .with_border_subtitle(RichText::plain(" 151 B in 366 ms "))
}

fn view(key_value: &str) -> Node {
    let titlebar = Node::row(
        2,
        vec![
            markup(
                4,
                "[fg=#67e8c0][bold]Relay Console[/][/] [fg=#8298b8]1.4.0[/]",
            )
            .identified("title"),
            Node::label(5, "operator@array07.local").identified("user"),
        ],
    )
    .identified("titlebar");
    let (tree, ..) = tree();
    let collection = Node::column(
        19,
        vec![
            Node::widget(TREE, Widget::tree(tree)).identified("tree"),
            Node::label(18, "Update one stored reading").identified("description"),
        ],
    )
    .identified("collection")
    .class("panel")
    .with_border_title(RichText::plain(" Collection "))
    .with_border_subtitle(RichText::plain(" array-07 telemetry "));
    let right =
        Node::column(28, vec![request_panel(key_value), response_panel()]).identified("right");
    let footer =
        Node::footer(7, FooterOptions::default()).with_footer_hint_styles(FooterHintStyles {
            key: FooterRunStyle::new(ChromeTextStyle::new(TextStyle {
                foreground: Some(Color::Rgb(183, 164, 255)),
                bold: Some(true),
                ..TextStyle::default()
            })),
            description: FooterRunStyle::new(ChromeTextStyle::new(TextStyle {
                foreground: Some(Color::Rgb(173, 196, 229)),
                ..TextStyle::default()
            }))
            .with_padding(1, 2),
        });
    Node::column(
        1,
        vec![
            titlebar,
            request_bar(),
            Node::row(6, vec![collection, right]).identified("body"),
            footer.identified("footer"),
        ],
    )
    .identified("console")
}

fn key(key: KeySymbol) -> InteractionInput {
    InteractionInput::Key {
        key,
        phase: KeyPhase::Press,
        modifiers: Modifiers::default(),
    }
}

fn interact(session: &mut Session, input: InteractionInput) -> Result<(), Error> {
    session.inject_interaction(input)?;
    session.poll_interaction(Duration::ZERO)?;
    Ok(())
}

fn bind(
    session: &mut Session,
    shortcut: KeySymbol,
    control: bool,
    action: u64,
    label: &str,
) -> Result<(), Error> {
    session.bind_key(
        BindingScope::Global,
        KeyBinding {
            shortcut: Shortcut {
                key: shortcut,
                modifiers: Modifiers {
                    control,
                    ..Modifiers::default()
                },
            },
            action,
            label: label.into(),
            priority: 0,
            repeat: false,
            id: None,
        },
    )
}

/// Answer the key field's completion requests from the known header names.
fn complete_key(session: &mut Session) -> Result<(), Error> {
    if let Some(request) = session.begin_field_completion(KEY)? {
        let suggestion = matches(&request.value).first().map(|name| {
            // Keep the typed prefix and complete with the name's remainder.
            format!("{}{}", request.value, &name[request.value.len()..])
        });
        session.finish_field_completion(KEY, request.ticket, suggestion)?;
    }
    Ok(())
}

/// Expand every folder of the collection through injected key presses, then
/// leave the tree cursor on the open request. Rows are counted in display
/// order with all folders open.
fn expand_collection(session: &mut Session) -> Result<(), Error> {
    let (_, folders, open) = tree();
    session.focus(TREE)?;
    let mut row = 0;
    for target in folders.into_iter().chain([open]) {
        for _ in row..target {
            interact(session, key(KeySymbol::Down))?;
        }
        row = target;
        if target != open {
            interact(session, key(KeySymbol::Right))?;
        }
    }
    Ok(())
}

fn main() -> Result<(), Error> {
    let svg = std::env::args().any(|arg| arg == "--svg");
    let mut session = if svg {
        Session::headless(Size::new(120, 40), Theme::default())?
    } else {
        Session::live_with_input(
            Theme::default(),
            InputModes {
                mouse: true,
                ..InputModes::default()
            },
        )?
    };
    session.set_stylesheet(CSS)?;
    let mut key_value = String::new();
    session.submit(view(&key_value))?;
    bind(&mut session, KeySymbol::Character('j'), true, SEND, "Send")?;
    bind(
        &mut session,
        KeySymbol::Character('t'),
        true,
        METHOD,
        "Method",
    )?;
    bind(&mut session, KeySymbol::Character('s'), true, 3, "Save")?;
    bind(&mut session, KeySymbol::Character('n'), true, 4, "New")?;
    bind(
        &mut session,
        KeySymbol::Character('p'),
        true,
        COMMANDS,
        "Commands",
    )?;
    bind(&mut session, KeySymbol::Character('o'), true, TREE, "Jump")?;
    bind(&mut session, KeySymbol::Escape, false, QUIT, "Quit")?;
    if svg {
        // Injected input is only available to a headless session. A live
        // session starts with the folders closed; Right or a click opens them.
        expand_collection(&mut session)?;
        session.focus(KEY)?;
        for letter in "X-St".chars() {
            interact(&mut session, key(KeySymbol::Character(letter)))?;
        }
    } else {
        session.focus(KEY)?;
    }
    loop {
        complete_key(&mut session)?;
        let typed = session.widget_value(KEY)?.value().to_owned();
        if typed != key_value {
            key_value = typed;
            session.submit(view(&key_value))?;
        }
        let response = session.widget_value(JSON)?;
        let caret = position(response.value(), response.cursor());
        session.update(&[termite::Update {
            key: POSITION,
            property: termite::Property::Text(caret),
        }])?;
        let frame = session.draw()?;
        if svg {
            println!("{}", frame.snapshot_svg());
            break;
        }
        match session
            .poll_interaction(Duration::from_millis(50))?
            .map(|event| event.outcome)
        {
            Some(Event::Quit | Event::Action(QUIT)) => break,
            Some(Event::Action(SEND)) => {
                session.notify(
                    Notification::new(RichText::plain("200 OK in 366 ms"))
                        .with_title("PUT readings/7"),
                )?;
            }
            Some(Event::Action(target @ (METHOD | TREE))) => session.focus(target)?,
            _ => {}
        }
    }
    session.close()
}
