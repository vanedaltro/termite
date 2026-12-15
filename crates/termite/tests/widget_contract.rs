//! The third-party widget contract: one widget drawn in immediate and
//! retained mode, stylesheet parts, event routing, focus and messages, and
//! scene-protocol custom widgets.

use std::time::Duration;

use termite::accessibility::Role;
use termite::immediate::{Buffer, CellStyle, ImmediateTerminal};
use termite::widget_api::{
    self, Accessibility, CustomEvent, CustomWidget, EventContext, EventResult, Measure, PartStyles,
    RenderContext, WidgetHandle, WidgetInput, testing,
};
use termite::{
    Color, DrawingCommand, DrawingShape, DrawingStep, Event, InteractionInput, KeyPhase, KeySymbol,
    Modifiers, Node, Point, PointerButton, PointerKind, Rect, Session, Size, Theme, WidgetOutcome,
};

/// A horizontal meter that Left and Right change and a click sets.
#[derive(Debug, Default)]
struct Meter {
    value: u16,
    focus_changes: Vec<bool>,
}

impl CustomWidget for Meter {
    fn type_name(&self) -> &str {
        "meter"
    }

    fn render(&self, area: Rect, buffer: &mut Buffer, context: &RenderContext<'_>) {
        let fill = CellStyle::new()
            .fg(Color::Rgb(80, 200, 120))
            .patch(context.part("fill"));
        let track = CellStyle::new().fg(Color::Rgb(90, 90, 90));
        for column in 0..area.width {
            let (symbol, style) = if column < self.value {
                ("█", fill)
            } else {
                ("·", track)
            };
            buffer.set_string(area.x + i32::from(column), area.y, symbol, style);
        }
        if context.focused() {
            buffer.set_string(area.x, area.y + 1, "focused", CellStyle::new().bold());
        }
    }

    fn measure(&self, available: Size) -> Measure {
        Measure::new(Size::new(4, 2), Size::new(available.columns.min(10), 2))
    }

    fn focusable(&self) -> bool {
        true
    }

    fn handle_event(&mut self, event: &WidgetInput, context: &mut EventContext) -> EventResult {
        match event {
            WidgetInput::Key {
                key: KeySymbol::Right,
                ..
            } => self.value += 1,
            WidgetInput::Key {
                key: KeySymbol::Left,
                ..
            } => self.value = self.value.saturating_sub(1),
            WidgetInput::Pointer {
                column,
                kind: PointerKind::Down(PointerButton::Left),
                ..
            } => self.value = column + 1,
            WidgetInput::Focus { focused } => {
                self.focus_changes.push(*focused);
                return EventResult::Ignored;
            }
            _ => return EventResult::Ignored,
        }
        context.emit(format!("value:{}", self.value));
        EventResult::Consumed
    }

    fn parts(&self) -> &[&str] {
        &["fill"]
    }

    fn classes(&self) -> Vec<String> {
        if self.value >= 5 {
            vec!["-high".into()]
        } else {
            Vec::new()
        }
    }

    fn accessibility(&self) -> Accessibility {
        Accessibility::new(Role::Meter)
            .label("Meter")
            .value(self.value.to_string())
    }
}

fn key(symbol: KeySymbol) -> InteractionInput {
    InteractionInput::Key {
        key: symbol,
        phase: KeyPhase::Press,
        modifiers: Modifiers::default(),
    }
}

fn press(column: u16, row: u16) -> InteractionInput {
    InteractionInput::Pointer {
        column,
        row,
        pointer: PointerKind::Down(PointerButton::Left),
        modifiers: Modifiers::default(),
    }
}

fn route(session: &mut Session, input: InteractionInput) -> Event {
    session.inject_interaction(input).unwrap();
    session
        .poll_interaction(Duration::ZERO)
        .unwrap()
        .expect("routed input")
        .outcome
}

fn outcomes(session: &mut Session) -> Vec<WidgetOutcome> {
    std::iter::from_fn(|| session.poll_widget().unwrap())
        .map(|event| event.outcome)
        .collect()
}

#[test]
fn one_widget_draws_the_same_cells_in_both_modes() {
    for value in [0, 3, 10] {
        let handle = WidgetHandle::new(Meter {
            value,
            ..Meter::default()
        });
        for size in [Size::new(10, 2), Size::new(7, 3)] {
            let text = testing::assert_modes_match(&handle, size, Theme::default(), "");
            assert!(text.contains("focused"), "{text}");
        }
    }
}

#[test]
fn stylesheet_parts_match_part_styles_in_immediate_mode() {
    let css = "meter > .meter--fill { color: #ff0000; text-style: bold; }";
    let handle = WidgetHandle::new(Meter {
        value: 4,
        ..Meter::default()
    });
    let size = Size::new(10, 2);
    let retained = testing::retained_frame(&handle, size, Theme::default(), css).unwrap();
    let parts = PartStyles::new().with("fill", CellStyle::new().fg(Color::Rgb(255, 0, 0)).bold());
    let immediate = handle
        .read(|meter| testing::immediate_frame(meter, size, Theme::default(), &parts))
        .unwrap();
    assert_eq!(retained.snapshot_text(), immediate.snapshot_text());
    let unstyled = testing::retained_frame(&handle, size, Theme::default(), "").unwrap();
    assert_ne!(retained.snapshot_text(), unstyled.snapshot_text());
    let cell = retained.cell(0, 0).unwrap();
    assert_eq!(cell.style().foreground, Color::Rgb(255, 0, 0));
    assert!(cell.style().bold);
}

#[test]
fn retained_widgets_take_focus_keys_and_pointer_presses() {
    let meter = WidgetHandle::new(Meter::default());
    let mut session = Session::headless(Size::new(12, 4), Theme::default()).unwrap();
    session
        .submit(Node::column(
            1,
            vec![Node::button(2, "Go", 7), Node::custom_widget(3, &meter)],
        ))
        .unwrap();
    session.draw().unwrap();
    assert_eq!(session.focused_key(), Some(2));

    // Tab reaches the widget, which hears about it.
    assert_eq!(route(&mut session, key(KeySymbol::Tab)), Event::Updated);
    assert_eq!(session.focused_key(), Some(3));
    assert_eq!(meter.read(|m| m.focus_changes.clone()), vec![true]);

    // A consumed key repaints and reports the widget's message.
    assert_eq!(route(&mut session, key(KeySymbol::Right)), Event::Updated);
    assert_eq!(route(&mut session, key(KeySymbol::Right)), Event::Updated);
    assert_eq!(meter.read(|m| m.value), 2);
    assert_eq!(
        outcomes(&mut session),
        vec![
            WidgetOutcome::CustomMessage {
                message: "value:1".into()
            },
            WidgetOutcome::CustomMessage {
                message: "value:2".into()
            },
        ]
    );
    let frame = session.draw().unwrap();
    assert!(frame.snapshot_text().contains("██·"));

    // An ignored key continues to the application without a message.
    route(&mut session, key(KeySymbol::Character('x')));
    assert!(outcomes(&mut session).is_empty());
    assert_eq!(meter.read(|m| m.value), 2);

    // Tab leaves the widget, which hears about it, and keys stop reaching it.
    route(&mut session, key(KeySymbol::Tab));
    assert_eq!(session.focused_key(), Some(2));
    assert_eq!(meter.read(|m| m.focus_changes.clone()), vec![true, false]);
    route(&mut session, key(KeySymbol::Right));
    assert_eq!(meter.read(|m| m.value), 2);

    // A press focuses it and arrives relative to its top-left cell.
    let geometry = session.draw().unwrap().content_geometry(3).unwrap();
    let (x, y) = (geometry.bounds.x as u16, geometry.bounds.y as u16);
    route(&mut session, press(x + 5, y));
    assert_eq!(session.focused_key(), Some(3));
    assert_eq!(meter.read(|m| m.value), 6);
    assert_eq!(
        session.custom_accessibility(3),
        Some(Accessibility::new(Role::Meter).label("Meter").value("6"))
    );
}

#[test]
fn type_selectors_and_state_classes_match_custom_widgets() {
    let meter = WidgetHandle::new(Meter {
        value: 4,
        ..Meter::default()
    });
    let mut session = Session::headless(Size::new(12, 3), Theme::default()).unwrap();
    session
        .submit(Node::column(
            1,
            vec![Node::label(2, "x"), Node::custom_widget(3, &meter)],
        ))
        .unwrap();
    assert_eq!(session.query("meter").unwrap(), vec![3]);
    assert_eq!(session.query("custom").unwrap(), vec![3]);
    assert!(session.query(".-high").unwrap().is_empty());
    session.draw().unwrap();
    route(&mut session, key(KeySymbol::Right));
    assert_eq!(session.query(".-high").unwrap(), vec![3]);
}

#[test]
fn the_retained_view_sizes_widgets_by_their_preferred_size() {
    let meter = WidgetHandle::new(Meter::default());
    let mut session = Session::headless(Size::new(30, 8), Theme::default()).unwrap();
    session
        .submit(Node::column(
            1,
            vec![Node::custom_widget(2, &meter), Node::label(3, "below")],
        ))
        .unwrap();
    let frame = session.draw().unwrap();
    assert_eq!(frame.content_geometry(2).unwrap().bounds.height, 2);
    assert_eq!(frame.content_geometry(3).unwrap().bounds.y, 2);
}

#[test]
fn updating_a_handle_repaints_a_rebuilt_view() {
    let meter = WidgetHandle::new(Meter::default());
    let mut session = Session::headless(Size::new(10, 2), Theme::default()).unwrap();
    session.submit(Node::custom_widget(1, &meter)).unwrap();
    assert!(
        session
            .draw()
            .unwrap()
            .snapshot_text()
            .contains("··········")
    );
    meter.update(|m| m.value = 3);
    session.submit(Node::custom_widget(1, &meter)).unwrap();
    assert!(
        session
            .draw()
            .unwrap()
            .snapshot_text()
            .contains("███·······")
    );
}

#[test]
fn immediate_dispatch_converts_inputs_and_collects_messages() {
    let mut meter = Meter::default();
    let area = Rect::new(2, 1, 10, 2);
    let outcome = widget_api::dispatch(&mut meter, &press(5, 1), area);
    assert_eq!(outcome.result, EventResult::Consumed);
    assert_eq!(outcome.messages, vec!["value:4".to_owned()]);
    let outside = widget_api::dispatch(&mut meter, &press(1, 1), area);
    assert_eq!(outside.result, EventResult::Ignored);
    let mut terminal = ImmediateTerminal::headless(Size::new(14, 3), Theme::default()).unwrap();
    let frame = terminal
        .draw(|frame| frame.render_custom(&meter, area))
        .unwrap();
    assert!(frame.snapshot_text().contains("  ████······"));
}

#[test]
fn immediate_rendering_is_clipped_to_the_area() {
    struct Spill;
    impl CustomWidget for Spill {
        fn type_name(&self) -> &str {
            "spill"
        }
        fn render(&self, area: Rect, buffer: &mut Buffer, _: &RenderContext<'_>) {
            buffer.set_string(area.x - 1, area.y, "xxxxxxxx", CellStyle::new());
        }
    }
    let mut terminal = ImmediateTerminal::headless(Size::new(8, 1), Theme::default()).unwrap();
    let frame = terminal
        .draw(|frame| frame.render_custom(&Spill, Rect::new(2, 0, 3, 1)))
        .unwrap();
    let text = frame.snapshot_text();
    assert!(text.contains("  xxx   "), "{text}");
}

#[test]
fn invalid_type_names_are_rejected() {
    let mut session = Session::headless(Size::new(4, 1), Theme::default()).unwrap();
    let node = Node::custom_drawing(1, "Bad Name", Size::new(2, 1), Vec::new(), false);
    assert!(session.submit(node).is_err());
}

#[test]
fn scene_custom_widgets_queue_their_inputs() {
    let mut session = Session::headless(Size::new(10, 3), Theme::default()).unwrap();
    let steps = vec![DrawingStep::Command(DrawingCommand::new(
        DrawingShape::Text {
            at: Point { x: 0, y: 0 },
            text: "[knob]".into(),
        },
    ))];
    session
        .submit(Node::column(
            1,
            vec![
                Node::label(2, "top"),
                Node::custom_drawing(3, "knob", Size::new(6, 1), steps, true),
            ],
        ))
        .unwrap();
    let frame = session.draw().unwrap();
    assert!(frame.snapshot_text().contains("[knob]"));
    assert_eq!(session.focused_key(), Some(3));
    assert_eq!(
        outcomes(&mut session),
        vec![WidgetOutcome::CustomEvent {
            event: CustomEvent::Focus { focused: true }
        }]
    );
    assert_eq!(route(&mut session, key(KeySymbol::Up)), Event::Updated);
    // Escape is reported but not taken.
    route(&mut session, key(KeySymbol::Escape));
    route(&mut session, press(4, 1));
    assert_eq!(
        outcomes(&mut session),
        vec![
            WidgetOutcome::CustomEvent {
                event: CustomEvent::Key {
                    key: KeySymbol::Up,
                    modifiers: Modifiers::default(),
                    repeat: false,
                }
            },
            WidgetOutcome::CustomEvent {
                event: CustomEvent::Key {
                    key: KeySymbol::Escape,
                    modifiers: Modifiers::default(),
                    repeat: false,
                }
            },
            WidgetOutcome::CustomEvent {
                event: CustomEvent::Pointer {
                    column: 4,
                    row: 0,
                    pointer: PointerKind::Down(PointerButton::Left),
                    modifiers: Modifiers::default(),
                }
            },
        ]
    );
}

/// A widget that implements only the required methods.
struct Minimal(&'static str);

impl CustomWidget for Minimal {
    fn type_name(&self) -> &str {
        self.0
    }

    fn render(&self, area: Rect, buffer: &mut Buffer, _: &RenderContext<'_>) {
        buffer.set_string(area.x, area.y, "m", CellStyle::new());
    }
}

#[test]
fn a_minimal_widget_uses_the_defaults() {
    let mut minimal = Minimal("minimal");
    assert_eq!(
        minimal.measure(Size::new(40, 10)),
        Measure::fixed(Size::new(1, 1))
    );
    assert!(!minimal.focusable());
    assert!(minimal.parts().is_empty() && minimal.classes().is_empty());
    assert_eq!(minimal.accessibility(), Accessibility::default());
    let outcome = widget_api::dispatch(&mut minimal, &press(0, 0), Rect::new(0, 0, 4, 1));
    assert_eq!(outcome.result, EventResult::Ignored);

    let handle = WidgetHandle::new(Minimal("minimal"));
    let mut session = Session::headless(Size::new(4, 2), Theme::default()).unwrap();
    session
        .submit(Node::column(
            1,
            vec![Node::custom_widget(2, &handle), Node::label(3, "x")],
        ))
        .unwrap();
    let frame = session.draw().unwrap();
    assert_eq!(frame.content_geometry(2).unwrap().bounds.height, 1);
    assert_eq!(session.focused_key(), None);
    let mut terminal = ImmediateTerminal::headless(Size::new(4, 1), Theme::default()).unwrap();
    let immediate = terminal
        .draw(|frame| frame.render_custom(&Minimal("minimal"), frame.area()))
        .unwrap();
    assert!(immediate.snapshot_text().contains("|m   |"));

    for name in ["Minimal", "two words", "9lives"] {
        let handle = WidgetHandle::new(Minimal(name));
        let mut session = Session::headless(Size::new(4, 1), Theme::default()).unwrap();
        assert!(
            session.submit(Node::custom_widget(1, &handle)).is_err(),
            "{name}"
        );
    }
}
