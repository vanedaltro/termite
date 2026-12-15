//! Immediate mode: frames, diffing, cursor, resize, events, the retained
//! adapters and the immediate demo's equivalence with its retained version.

#[allow(dead_code)]
#[path = "../examples/immediate_demo.rs"]
mod immediate_demo;

use std::time::Duration;

use immediate_demo::{DemoState, RETAINED_CSS, THEME};
use termite::immediate::{
    Block, BorderType, Buffer, CellStyle, Constraint, ImmediateEvent, ImmediateTerminal,
    ImmediateWidget, Layout, List, ListState, Paragraph, StatefulImmediateWidget,
};
use termite::testing::{Snapshots, compare_snapshots};
use termite::{
    Color, Cursor, InteractionInput, KeyPhase, KeySymbol, Modifiers, Node, Rect, RenderedFrame,
    RichText, Session, Size, Theme,
};

fn retained_frame(state: &DemoState, size: Size) -> RenderedFrame {
    let mut session = Session::headless(size, THEME).unwrap();
    session.set_stylesheet(RETAINED_CSS).unwrap();
    session
        .submit(immediate_demo::retained_view(state, size))
        .unwrap();
    session.draw().unwrap()
}

fn immediate_frame(state: &mut DemoState, size: Size) -> RenderedFrame {
    let mut terminal = ImmediateTerminal::headless(size, THEME).unwrap();
    terminal
        .draw(|frame| immediate_demo::draw(frame, state))
        .unwrap()
}

fn assert_same(state: &mut DemoState, size: Size) {
    let immediate = immediate_frame(state, size);
    let retained = retained_frame(state, size);
    let comparison = compare_snapshots(&retained.snapshot_text(), &immediate.snapshot_text());
    assert_eq!(
        comparison.differing_cells, 0,
        "tab {} at {size:?}:\n{}",
        state.tab, comparison.diff
    );
    assert_eq!(
        immediate.snapshot_attributed_bytes(),
        retained.snapshot_attributed_bytes()
    );
}

#[test]
fn immediate_demo_matches_its_retained_version_cell_for_cell() {
    for size in [Size::new(80, 30), Size::new(100, 24), Size::new(61, 27)] {
        for tab in 0..immediate_demo::TAB_TITLES.len() {
            for tick in [0, 17] {
                let mut state = DemoState {
                    tab,
                    tick,
                    ..DemoState::default()
                };
                assert_same(&mut state, size);
            }
        }
        // A selection below the visible rows scrolls the list in both.
        let mut state = DemoState::default();
        state.list.select(Some(5));
        assert_same(&mut state, size);
    }
}

#[test]
fn immediate_demo_snapshots() {
    let snapshots =
        Snapshots::new(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/snapshots")).svg(true);
    for tab in 0..immediate_demo::TAB_TITLES.len() {
        let mut state = DemoState {
            tab,
            tick: 5,
            ..DemoState::default()
        };
        let mut frame = immediate_frame(&mut state, Size::new(80, 30));
        snapshots.assert(&mut frame, &format!("immediate-demo-{tab}"));
    }
}

fn terminal(columns: u16, rows: u16) -> ImmediateTerminal {
    ImmediateTerminal::headless(Size::new(columns, rows), Theme::default()).unwrap()
}

fn key(symbol: KeySymbol) -> InteractionInput {
    InteractionInput::Key {
        key: symbol,
        phase: KeyPhase::Press,
        modifiers: Modifiers::default(),
    }
}

#[test]
fn frames_start_blank_and_replace_the_previous_frame() {
    let mut terminal = terminal(12, 2);
    let first = terminal
        .draw(|frame| {
            assert_eq!(frame.area(), Rect::new(0, 0, 12, 2));
            assert_eq!(frame.count(), 0);
            frame
                .buffer_mut()
                .set_string(0, 0, "first", CellStyle::new().fg(Color::BrightCyan));
            frame.render_widget("second row", Rect::new(1, 1, 11, 1));
        })
        .unwrap();
    assert!(
        first
            .snapshot_text()
            .contains("|first       |\n| second row |")
    );
    assert_eq!(
        first.cell(0, 0).unwrap().style().foreground,
        Color::BrightCyan
    );
    // Nothing carries over: the next frame draws only what it is told to.
    let second = terminal
        .draw(|frame| {
            assert_eq!(frame.count(), 1);
            frame.render_widget("x", frame.area());
        })
        .unwrap();
    assert!(
        second
            .snapshot_text()
            .contains("|x           |\n|            |")
    );
    assert_eq!(terminal.frame_count(), 2);
}

#[test]
fn the_cursor_shows_only_while_a_frame_places_it() {
    let mut terminal = terminal(10, 3);
    terminal
        .draw(|frame| frame.set_cursor_position((4, 2)))
        .unwrap();
    assert_eq!(
        terminal.session().cursor().unwrap(),
        Some(Cursor { column: 4, row: 2 })
    );
    terminal.draw(|_| {}).unwrap();
    assert_eq!(terminal.session().cursor().unwrap(), None);
    // A position outside the frame is ignored.
    terminal
        .draw(|frame| frame.set_cursor_position((10, 0)))
        .unwrap();
    assert_eq!(terminal.session().cursor().unwrap(), None);
}

#[test]
fn a_resize_is_reported_and_the_next_frame_has_the_new_size() {
    let mut terminal = terminal(20, 5);
    terminal.draw(|_| {}).unwrap();
    assert!(
        terminal
            .inject(InteractionInput::Resize {
                columns: 30,
                rows: 7
            })
            .unwrap()
    );
    assert_eq!(
        terminal.poll_event(Duration::ZERO).unwrap(),
        Some(ImmediateEvent::Resized(Size::new(30, 7)))
    );
    assert_eq!(terminal.size().unwrap(), Size::new(30, 7));
    let mut seen = Rect::default();
    let frame = terminal.draw(|frame| seen = frame.area()).unwrap();
    assert_eq!(seen, Rect::new(0, 0, 30, 7));
    assert_eq!(frame.size(), Size::new(30, 7));
}

#[test]
fn keys_posts_and_wakes_reach_the_loop() {
    let mut terminal = terminal(20, 5);
    assert!(terminal.inject(key(KeySymbol::Character('q'))).unwrap());
    assert_eq!(
        terminal.poll_event(Duration::ZERO).unwrap(),
        Some(ImmediateEvent::Input(key(KeySymbol::Character('q'))))
    );
    assert_eq!(terminal.poll_event(Duration::ZERO).unwrap(), None);

    // A post from another thread ends a long wait with the message.
    let waker = terminal.waker();
    let sender = std::thread::spawn(move || waker.post_text(7, "done").unwrap());
    let started = std::time::Instant::now();
    let event = terminal.poll_event(Duration::from_secs(30)).unwrap();
    sender.join().unwrap();
    assert!(started.elapsed() < Duration::from_secs(10));
    match event {
        Some(ImmediateEvent::Posted(message)) => {
            assert_eq!((message.tag, message.payload.as_deref()), (7, Some("done")));
        }
        other => panic!("expected the posted message, got {other:?}"),
    }

    // A wake with no message ends the wait without an event.
    let waker = terminal.waker();
    let sender = std::thread::spawn(move || assert!(waker.wake()));
    let started = std::time::Instant::now();
    assert_eq!(terminal.poll_event(Duration::from_secs(30)).unwrap(), None);
    sender.join().unwrap();
    assert!(started.elapsed() < Duration::from_secs(10));

    terminal.post(9, None).unwrap();
    assert!(matches!(
        terminal.poll_event(Duration::ZERO).unwrap(),
        Some(ImmediateEvent::Posted(message)) if message.tag == 9
    ));
}

#[test]
fn a_tokio_task_posts_to_an_immediate_loop() {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_time()
        .build()
        .unwrap();
    let mut terminal = terminal(20, 3);
    let waker = terminal.waker();
    runtime.block_on(async {
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(5)).await;
            waker.post_text(1, "42 ms").unwrap();
        });
        let event = tokio::time::timeout(Duration::from_secs(30), terminal.next_event_async())
            .await
            .expect("the posted message arrives")
            .unwrap();
        let ImmediateEvent::Posted(message) = event else {
            panic!("expected a posted message, got {event:?}");
        };
        let frame = terminal
            .draw(|frame| frame.render_widget(message.payload.as_deref().unwrap(), frame.area()))
            .unwrap();
        assert!(frame.snapshot_text().contains("|42 ms"));
    });
}

/// A widget that counts how often it was drawn in state the caller keeps.
struct Counter;

impl StatefulImmediateWidget for Counter {
    type State = u32;

    fn render(self, area: Rect, buffer: &mut Buffer, state: &mut u32) {
        *state += 1;
        buffer.set_string(area.x, area.y, &format!("drawn {state}"), CellStyle::new());
    }
}

#[test]
fn stateful_widgets_keep_application_state_between_frames() {
    let mut terminal = terminal(12, 4);
    let mut count = 0;
    let mut list_state = ListState::default().with_selected(Some(3));
    let list = List::plain(["a", "b", "c", "d"]).highlight_symbol("> ");
    for _ in 0..2 {
        terminal
            .draw(|frame| {
                let [top, bottom] = Layout::vertical([Constraint::Length(1), Constraint::Fill(1)])
                    .areas(frame.area());
                frame.render_stateful_widget(Counter, top, &mut count);
                frame.render_stateful_widget(&list, bottom, &mut list_state);
            })
            .unwrap();
    }
    assert_eq!(count, 2);
    assert_eq!(list_state.offset(), 1);
    let text = terminal.current_frame().unwrap().snapshot_text();
    assert!(
        text.contains("|drawn 2     |\n|  b         |\n|  c         |\n|> d         |"),
        "{text}"
    );
}

#[test]
fn retained_nodes_render_into_frame_regions_with_the_stylesheet() {
    let mut terminal = terminal(20, 5);
    terminal
        .set_stylesheet("#note { color: #ff0000; }")
        .unwrap();
    let frame = terminal
        .draw(|frame| {
            let block = Block::new().border(BorderType::Rounded);
            let inner = block.inner(frame.area());
            frame.render_widget(&block, frame.area());
            frame.render_node(Node::label(1, "retained").with_id("note"), inner);
            // Immediate drawing after the node paints over it.
            frame.buffer_mut().set_string(1, 1, "R", CellStyle::new());
        })
        .unwrap();
    let text = frame.snapshot_text();
    assert!(text.contains("|│Retained          │|"), "{text}");
    assert_eq!(
        frame.cell(2, 1).unwrap().style().foreground,
        Color::Rgb(255, 0, 0)
    );

    // An invalid node fails the draw and keeps the previous frame.
    let error = terminal
        .draw(|frame| {
            frame.render_widget("changed", frame.area());
            frame.render_node(
                Node::column(1, vec![Node::label(2, "a"), Node::label(2, "b")]),
                frame.area(),
            );
        })
        .unwrap_err();
    assert!(matches!(error, termite::Error::InvalidView(_)), "{error:?}");
    assert_eq!(terminal.current_frame().unwrap().snapshot_text(), text);
    assert!(terminal.set_stylesheet("#note { color: ").is_err());
}

#[test]
fn an_immediate_region_paints_inside_a_retained_view() {
    let mut session = Session::headless(Size::new(24, 6), Theme::default()).unwrap();
    session
        .set_stylesheet("#panel { border: round; height: 5; } #canvas { height: 1fr; }")
        .unwrap();
    session
        .submit(Node::column(
            1,
            vec![
                Node::column(
                    2,
                    vec![
                        Node::immediate(3, Size::new(4, 1), |frame| {
                            let area = frame.area();
                            let label = format!("{}x{}", area.width, area.height);
                            frame.render_widget(Paragraph::plain(label), area);
                            frame.render_node(
                                Node::label(1, "inner node"),
                                Rect::new(0, 1, area.width, 1),
                            );
                            frame.set_style(
                                Rect::new(0, 2, 3, 1),
                                CellStyle::new().bg(Color::Indexed(2)),
                            );
                        })
                        .with_id("canvas"),
                    ],
                )
                .with_id("panel"),
                Node::label(4, "below"),
            ],
        ))
        .unwrap();
    let frame = session.draw().unwrap();
    let text = frame.snapshot_text();
    assert!(text.contains("|│22x3                  │|"), "{text}");
    assert!(text.contains("|│inner node            │|"), "{text}");
    assert!(text.contains("|below                   |"), "{text}");
    assert_eq!(
        frame.cell(1, 3).unwrap().style().background,
        Color::Indexed(2)
    );
    assert_eq!(
        session.component(3).unwrap().kind,
        termite::ComponentKind::Buffer
    );
}

#[test]
fn immediate_snapshots_match_the_svg_and_text_helpers() {
    let mut terminal = terminal(16, 3);
    terminal
        .draw(|frame| {
            let paragraph = Paragraph::new(RichText::plain("snapshot"))
                .block(Block::bordered().title_text("T"));
            frame.render_widget(&paragraph, frame.area());
        })
        .unwrap();
    let snapshots =
        Snapshots::new(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/snapshots")).svg(true);
    snapshots.assert(&mut terminal, "immediate-paragraph");
    let frame = terminal.current_frame().unwrap();
    assert!(frame.snapshot_svg().starts_with("<svg"));
}

#[test]
fn widgets_compose_through_references_and_closures() {
    let mut buffer = Buffer::empty(Rect::new(0, 0, 6, 2));
    let fill = |area: Rect, buffer: &mut Buffer| buffer.fill(area, "·", CellStyle::new());
    fill.render(Rect::new(0, 1, 6, 1), &mut buffer);
    (&Paragraph::plain("ab")).render(Rect::new(0, 0, 6, 1), &mut buffer);
    assert_eq!(buffer.lines(), ["ab    ", "······"]);
}

#[test]
fn a_failed_fallible_draw_keeps_the_previous_frame() {
    let mut terminal = terminal(10, 1);
    terminal
        .draw(|frame| frame.render_widget("kept", frame.area()))
        .unwrap();
    let result: Result<RenderedFrame, termite::Error> = terminal.try_draw(|frame| {
        frame.render_widget("replaced", frame.area());
        Err(termite::Error::InvalidSize)
    });
    assert!(matches!(result, Err(termite::Error::InvalidSize)));
    assert!(
        terminal
            .current_frame()
            .unwrap()
            .snapshot_text()
            .contains("|kept      |")
    );
    assert_eq!(terminal.frame_count(), 1);
}

/// The browser page (the WebAssembly transport) paints immediate frames
/// presented from its dispatch callback.
#[cfg(feature = "web")]
#[test]
fn an_immediate_renderer_presents_through_a_browser_page() {
    use serde_json::{Value, json};
    use termite::browser::{BrowserPage, PageResponse};
    use termite::immediate::ImmediateRenderer;

    fn text(response: PageResponse) -> String {
        let PageResponse::Frame(body) = response else {
            panic!("expected a frame, got {response:?}");
        };
        let payload: Value = serde_json::from_str(&body).unwrap();
        let columns = payload["frame"]["columns"].as_u64().unwrap() as usize;
        payload["frame"]["cells"]
            .as_array()
            .unwrap()
            .chunks(columns)
            .map(|row| {
                row.iter()
                    .map(|cell| cell["symbol"].as_str().unwrap_or(""))
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
    let packet = |message: Value| {
        json!({"version": 1, "message": message})
            .to_string()
            .into_bytes()
    };
    let draw = |count: u32| {
        move |frame: &mut termite::immediate::Frame<'_>| {
            let label = format!("presses {count}");
            frame.render_widget(
                Paragraph::plain(label).block(Block::new().border(BorderType::Rounded)),
                frame.area(),
            );
        }
    };

    let mut renderer = ImmediateRenderer::new(Theme::default());
    let mut session = Session::headless(Size::new(14, 3), Theme::default()).unwrap();
    renderer.present(&mut session, draw(0)).unwrap();
    let mut page = BrowserPage::new(session).unwrap();
    let connect = packet(json!({
        "kind": "connect",
        "input": {"mouse": false, "paste": false, "focus": false, "key_phases": false},
        "columns": 14, "rows": 3,
    }));
    let now = Duration::from_secs(1);
    let shown = text(page.handle(&connect, now, |_, _| Ok(())).unwrap());
    assert_eq!(shown.lines().nth(1), Some("│presses 0   │"), "{shown}");
    let press = packet(json!({
        "kind": "input",
        "input": {"kind": "key", "key": {"character": "x"}, "phase": "press",
                  "modifiers": {"shift": false, "control": false, "alt": false, "super_key": false}},
    }));
    let mut count = 0;
    let shown = text(
        page.handle(&press, now, |session, _| {
            count += 1;
            renderer.present(session, draw(count))
        })
        .unwrap(),
    );
    assert_eq!(shown.lines().nth(1), Some("│presses 1   │"), "{shown}");
    assert_eq!(renderer.frame_count(), 2);
}
