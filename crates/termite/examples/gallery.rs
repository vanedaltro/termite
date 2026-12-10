use std::{collections::BTreeMap, time::Duration};

use termite::{
    AccessibilityOptions, BindingScope, Calendar, CalendarDate, Chart, ChartPoint, ChartRange,
    ChartSeries, Choice, ChoiceItem, ChoiceKind, Chrome, Drawing, DrawingCommand, DrawingShape,
    Easing, EditEvent, EditMode, Editor, EditorSyntax, Error, Event, InputModes, Key, KeyBinding,
    KeySymbol, LogView, MarkdownDocument, MarkdownView, Modifiers, Motion, MotionProperty,
    MotionTiming, MotionValue, Node, Pane, PaneMode, Point, Progress, Property, RichText,
    SeriesKind, Session, SessionOptions, Shortcut, Table, TableColumn, TableOptions, TableRow,
    Theme, Tree, TreeChildren, TreeEntry, Update, Validation, Viewport, Widget, WidgetOutcome,
    sparkline,
};

const TABS: Key = 2;
const CONTENT: Key = 10;
const EDITORS: Key = 20;
const CONTROLS: Key = 30;
const VISUALS: Key = 40;
const MOTION: Key = 50;
const STATUS: Key = 8;
const LOG: Key = 13;
const FLIGHT: u64 = 1;
const QUIT: u64 = 100;

fn pane(label: &str, node: Node) -> Pane {
    Pane {
        label: label.into(),
        node,
    }
}

fn content() -> Node {
    let source = "# Styled content\n\nText wraps across terminal cells. Try é and 星.\n\n\
                  ## Links and Markdown\n\n[Termite source](https://github.com/vanedaltro/termite)\n\n\
                  | Control | State |\n|---|---|\n|Editor|Ready|\n\n`code`";
    let text = RichText::from_markup("[bold]Markup[/] [fg=#30c6dc]and Markdown[/]")
        .expect("static gallery markup");
    let mut log = LogView::new(8, true);
    log.append_plain("Gallery initialized");
    let mut value =
        termite::display_value(&serde_json::json!({"session":{"terminal":true,"profiles":6}}));
    value.rows = Some(4);
    Node::column(
        CONTENT,
        vec![
            Node::rich_text(11, text),
            Node::widget(
                12,
                Widget::markdown(MarkdownView::new(MarkdownDocument::parse(source), 5)),
            ),
            Node::widget(LOG, Widget::log(log, 2)),
            Node::rich_text(14, value),
        ],
    )
}

fn editors() -> Node {
    let mut field = Editor::new(EditMode::Field, "");
    field.placeholder = "Type or paste here".into();
    field.validation = Validation::Required;
    field.set_suggestions(vec!["Termite".into(), "Terminals".into()]);
    let mut editor = Editor::new(EditMode::Document, "fn main() {\n    let ready = true;\n}");
    editor.line_numbers = true;
    editor.syntax = Some(EditorSyntax::Rust);
    let mut readonly = Editor::new(EditMode::Document, "{\"gallery\": true}");
    readonly.read_only = true;
    readonly.syntax = Some(EditorSyntax::Json);
    Node::column(
        EDITORS,
        vec![
            Node::label(21, "Editable field"),
            Node::widget(22, Widget::editor(field, 1)),
            Node::label(23, "Document · Ctrl+Z undo · Ctrl+Y redo"),
            Node::widget(24, Widget::editor(editor, 4)),
            Node::panes(
                25,
                PaneMode::Collapsible,
                vec![pane(
                    "Read-only JSON",
                    Node::widget(26, Widget::editor(readonly, 1)),
                )],
                Some(26),
            ),
        ],
    )
}

fn entry(key: Key, label: &str, children: TreeChildren) -> TreeEntry {
    TreeEntry {
        key,
        label: label.into(),
        children,
    }
}

fn controls() -> Node {
    let items = |names: &[&str]| {
        names
            .iter()
            .enumerate()
            .map(|(index, label)| ChoiceItem {
                key: index as u64 + 1,
                label: (*label).into(),
                disabled: *label == "Disabled",
                separator: false,
            })
            .collect()
    };
    let checkbox = Widget::Choice(Choice::new(
        ChoiceKind::Checkbox,
        items(&["Enable alerts"]),
        1,
    ));
    let radio = Widget::Choice(Choice::new(
        ChoiceKind::Radio,
        items(&["Fast", "Disabled", "Slow"]),
        3,
    ));
    let select = Widget::Choice(Choice::new(
        ChoiceKind::MultiSelect,
        items(&["Alpha", "Beta"]),
        2,
    ));
    let tree = Widget::tree(Tree::new(
        vec![
            entry(1, "project", TreeChildren::Directory("project".into())),
            entry(2, "missing", TreeChildren::Directory("missing".into())),
        ],
        4,
    ));
    let columns = [
        TableColumn {
            key: 1,
            header: "ID".into(),
            width: 4,
            footer: None,
        },
        TableColumn {
            key: 2,
            header: "Widget".into(),
            width: 13,
            footer: None,
        },
    ];
    let rows = ["Editor", "Calendar", "Chart"]
        .into_iter()
        .enumerate()
        .map(|(index, name)| TableRow {
            key: index as u64 + 1,
            cells: BTreeMap::from([(1, (index + 1).to_string()), (2, name.into())]),
        })
        .collect();
    let table = Widget::table(Table::new(
        columns.to_vec(),
        rows,
        TableOptions::new().with_height(4).with_pinned_columns(1),
    ));
    Node::column(
        CONTROLS,
        vec![
            Node::label(31, "Choices, directories, and tables"),
            Node::row(
                32,
                vec![
                    Node::widget(33, checkbox),
                    Node::widget(34, radio),
                    Node::widget(35, select),
                ],
            ),
            Node::row(36, vec![Node::widget(37, tree), Node::widget(38, table)]),
        ],
    )
}

fn visuals() -> Node {
    let range = ChartRange { min: 0, max: 8 };
    let chart = Chart {
        x: range,
        y: range,
        rows: 8,
        legend: true,
        x_label: Some("time".into()),
        y_label: Some("Series and samples".into()),
        series: vec![
            ChartSeries {
                name: "signal".into(),
                kind: SeriesKind::Line,
                marker: Some('·'),
                points: vec![
                    ChartPoint { x: -1, y: 1 },
                    ChartPoint { x: 4, y: 7 },
                    ChartPoint { x: 8, y: 2 },
                ],
            },
            ChartSeries {
                name: "samples".into(),
                kind: SeriesKind::Scatter,
                marker: Some('×'),
                points: vec![ChartPoint { x: 3, y: 4 }, ChartPoint { x: 5, y: 3 }],
            },
        ],
    };
    let date = CalendarDate {
        year: 2024,
        month: 2,
        day: 29,
    };
    let canvas = Drawing {
        columns: 16,
        rows: 2,
        commands: vec![DrawingCommand::new(DrawingShape::Pattern {
            at: Point { x: 0, y: 0 },
            lines: vec!["╔═ Cells ═╗".into(), "╚═════════╝".into()],
        })],
    };
    let progress = Progress {
        label: "Replay".into(),
        position: 6,
        total: Some(6),
        columns: 8,
        ..Progress::default()
    };
    Node::column(
        VISUALS,
        vec![
            Node::label(41, "Visual Gallery"),
            Node::row(
                42,
                vec![
                    Node::widget(43, Widget::chart(chart)),
                    Node::widget(
                        44,
                        Widget::Calendar(Calendar::new(date, [date]).expect("valid leap day")),
                    ),
                ],
            ),
            Node::rich_text(45, progress.display()),
            Node::rich_text(46, sparkline(&[1, 3, 2, 4, 7, 6, 8], 8, None)),
            Node::drawing(47, canvas),
        ],
    )
}

fn motion() -> Node {
    Node::column(
        MOTION,
        vec![
            Node::label(51, "Motion · F6 replay · F7 reduced motion"),
            Node::animated(52, FLIGHT, MotionProperty::X, Node::label(53, "◆")),
            Node::chrome(54, Chrome::Digits(4)),
        ],
    )
}

pub(crate) fn view() -> Node {
    Node::column(
        1,
        vec![
            Node::chrome(3, Chrome::Header),
            Node::chrome(4, Chrome::Separator),
            Node::panes(
                TABS,
                PaneMode::Tabs,
                vec![
                    pane("Content", content()),
                    pane("Editors", editors()),
                    pane("Controls", controls()),
                    pane("Visuals", visuals()),
                    pane("Motion", motion()),
                ],
                Some(CONTENT),
            ),
            Node::label(STATUS, ""),
            Node::chrome(9, Chrome::Footer),
        ],
    )
}

fn start_motion(session: &mut Session) -> Result<(), Error> {
    session.start_transition(
        FLIGHT,
        Motion {
            from: MotionValue::Number(0),
            to: MotionValue::Number(16),
            timing: MotionTiming::Duration(Duration::from_millis(550)),
            delay: Duration::from_millis(80),
            easing: Easing::EaseInOut,
        },
    )
}

pub(crate) fn bind(session: &mut Session) -> Result<(), Error> {
    for (key, label, action) in [
        (KeySymbol::Escape, "Exit", QUIT),
        (KeySymbol::Function(1), "Content", CONTENT),
        (KeySymbol::Function(2), "Editors", EDITORS),
        (KeySymbol::Function(3), "Controls", CONTROLS),
        (KeySymbol::Function(4), "Visuals", VISUALS),
        (KeySymbol::Function(5), "Motion", MOTION),
        (KeySymbol::Function(6), "Replay", 101),
        (KeySymbol::Function(7), "Reduce motion", 102),
    ] {
        session.bind_key(
            BindingScope::Global,
            KeyBinding {
                shortcut: Shortcut {
                    key,
                    modifiers: Modifiers::default(),
                },
                action,
                label: label.into(),
                priority: 0,
                repeat: false,
                id: None,
            },
        )?;
    }
    Ok(())
}

fn handle_widgets(session: &mut Session) -> Result<(), Error> {
    while let Some(event) = session.poll_widget()? {
        let status = match event.outcome {
            WidgetOutcome::DirectoryRequested { path, ticket, .. } => {
                let result = if path == "project" {
                    Ok(vec![
                        entry(3, "Cargo.toml", TreeChildren::Leaf),
                        entry(4, "README.md", TreeChildren::Leaf),
                    ])
                } else {
                    Err("directory unavailable".into())
                };
                session.finish_directory(event.key, ticket, result)?;
                continue;
            }
            WidgetOutcome::PaneChanged { pane: Some(MOTION) } => {
                start_motion(session)?;
                "Transition running".to_owned()
            }
            WidgetOutcome::Edit {
                event: EditEvent::Submitted(value),
            } => format!("Submitted {value}"),
            WidgetOutcome::Edit {
                event: EditEvent::ValidationError(error),
            } => error.to_owned(),
            WidgetOutcome::TextActivated { target } => format!("Activated {target:?}"),
            _ => continue,
        };
        session.update(&[Update {
            key: STATUS,
            property: Property::Text(status),
        }])?;
    }
    Ok(())
}

/// `--screen-reader` writes the linear screen-reader transcript instead of
/// painting cells (so does `TERMITE_SCREEN_READER=1`), and `--inline` or
/// `--fixed` select another viewport.
fn main() -> Result<(), Error> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let flag = |name: &str| arguments.iter().any(|argument| argument == name);
    let accessibility = AccessibilityOptions::from_environment();
    let mut session = Session::open(
        SessionOptions::new()
            .with_viewport(if flag("--inline") {
                Viewport::Inline { rows: 14 }
            } else if flag("--fixed") {
                Viewport::Fixed {
                    x: 2,
                    y: 1,
                    columns: 56,
                    rows: 14,
                }
            } else {
                Viewport::Fullscreen
            })
            .with_input(
                InputModes::NONE
                    .with_mouse(true)
                    .with_paste(true)
                    .with_focus(true)
                    .with_key_phases(false),
            )
            .with_accessibility(
                accessibility
                    .with_screen_reader(accessibility.screen_reader || flag("--screen-reader")),
            ),
        Theme::default(),
    )?;
    session.set_title("Termite Gallery")?;
    session.set_hyperlinks(std::env::args().any(|argument| argument == "--hyperlinks"))?;
    session.submit(view())?;
    bind(&mut session)?;
    let mut reduced = false;

    loop {
        session.draw()?;
        if let Some(routed) = session.poll_interaction(Duration::from_millis(40))? {
            match routed.outcome {
                Event::Quit | Event::Action(QUIT) => break,
                Event::Action(pane @ (CONTENT | EDITORS | CONTROLS | VISUALS | MOTION)) => {
                    session.set_active_pane(TABS, Some(pane))?;
                    session.focus(TABS)?;
                }
                Event::Action(101) => start_motion(&mut session)?,
                Event::Action(102) => {
                    reduced = !reduced;
                    session.set_reduced_motion(reduced)?;
                }
                _ => {}
            }
        }
        handle_widgets(&mut session)?;
        while session.poll_motion()?.is_some() {}
    }
    session.close()
}
