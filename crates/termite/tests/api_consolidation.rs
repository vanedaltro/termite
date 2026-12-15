//! The 0.6 Rust API consolidation for 1.0: errors with sources, one
//! `_with(options)` form per session operation, opaque identifiers, the
//! single role enum and the renamed types (design API-04, API-10, API-12 to
//! API-16, API-33).

use std::{error::Error as _, time::Duration};

use termite::{
    Error, Event, FieldPattern, InteractionInput, KeySymbol, LogScroll, LogView, Node,
    RenderedFrame, Session, SessionOptions, Size, TerminalInfo, TextDirection, Theme,
    TimerMissedTicks, TimerOptions, TransitionId, ViewError, Widget, WorkerOptions,
    WriteLogOptions,
    accessibility::{Accessible, Role},
    document::{self, DocumentError},
    widget_api::Accessibility,
};

fn session() -> Session {
    Session::headless(Size::new(20, 4), Theme::default()).unwrap()
}

#[test]
fn wrapped_errors_print_context_and_expose_the_cause_as_source() {
    let mut session = session();
    let error = session
        .submit(Node::column(
            1,
            vec![Node::label(2, "a"), Node::label(2, "b")],
        ))
        .unwrap_err();
    assert!(matches!(
        error,
        Error::InvalidView(ViewError::DuplicateKey(2))
    ));
    assert_eq!(error.to_string(), "invalid view");
    let source = error.source().expect("the view error is the source");
    assert!(source.to_string().contains('2'), "{source}");

    let style = session.set_stylesheet(".x { color: ").unwrap_err();
    assert_eq!(style.to_string(), "invalid stylesheet or style value");
    assert!(style.source().is_some());
}

#[test]
fn document_errors_chain_their_cause() {
    let mut session = session();
    let error = document::execute(&mut session, "{").unwrap_err();
    assert!(matches!(error, DocumentError::Syntax(_)));
    assert_eq!(error.to_string(), "invalid scene document");
    assert!(error.source().is_some());

    let runtime = document::execute(&mut session, r#"{"op":"focus","key":99}"#).unwrap_err();
    assert_eq!(runtime.to_string(), "scene operation failed");
    let cause = runtime.source().expect("the runtime error");
    assert!(cause.downcast_ref::<Error>().is_some());
}

#[test]
fn unsupported_operations_name_the_operation() {
    let mut session = session();
    match session.suspend_terminal() {
        Err(Error::UnsupportedOperation(unsupported)) => {
            assert_eq!(unsupported.operation(), "terminal suspension");
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn patterns_report_a_termite_error() {
    let error = FieldPattern::new("[").unwrap_err();
    assert!(!error.to_string().is_empty());
    let _: &dyn std::error::Error = &error;
}

#[test]
fn task_ids_are_assigned_by_the_session() {
    let mut session = session();
    session.submit(Node::label(1, "owner")).unwrap();
    let first = session
        .schedule_timer(1, Duration::from_secs(1), None, 5)
        .unwrap();
    let second = session
        .schedule_timer(1, Duration::from_secs(1), None, 6)
        .unwrap();
    assert_eq!((first.get(), second.get()), (1, 2));
    assert_eq!(first.to_string(), "1");
    assert_eq!(TransitionId::from(4), TransitionId::new(4));
}

#[test]
fn timer_options_carry_the_policy_and_the_name() {
    let mut session = session();
    session.submit(Node::label(1, "owner")).unwrap();
    let options = TimerOptions::new(Duration::from_secs(1))
        .with_repeat(Duration::from_secs(1))
        .with_missed_ticks(TimerMissedTicks::Skip)
        .with_name("clock");
    let timer = session.schedule_timer_with(1, options, 9).unwrap();
    let info = session.timer_info(timer).unwrap().expect("a pending timer");
    assert_eq!(info.name.as_deref(), Some("clock"));
    assert_eq!(info.missed_ticks, TimerMissedTicks::Skip);
}

#[test]
fn worker_options_opt_into_state_notifications() {
    let mut session = session();
    session.submit(Node::label(1, "owner")).unwrap();
    let options = WorkerOptions::new().with_notify(true);
    let (release, wait) = std::sync::mpsc::channel::<()>();
    let worker = session
        .spawn_worker_with(1, options, move |_| {
            wait.recv().ok();
            Ok(1)
        })
        .unwrap();
    let state = session
        .poll_worker_state()
        .unwrap()
        .expect("a state change");
    assert_eq!(state.worker.ticket, worker);
    release.send(()).unwrap();
}

#[test]
fn write_log_with_takes_every_option() {
    let mut session = session();
    session
        .submit(Node::widget(1, Widget::log(LogView::new(10, true), 3)))
        .unwrap();
    let options = WriteLogOptions::new()
        .with_wrap(true)
        .with_scroll(LogScroll::from(Some(true)));
    session.write_log_with(1, "ready", options).unwrap();
    let frame: RenderedFrame = session.draw().unwrap();
    let row: String = (0..5)
        .map(|x| frame.cell(x, 0).unwrap().symbol().to_owned())
        .collect();
    assert_eq!(row, "ready");
}

#[test]
fn headless_options_open_with_the_chosen_input() {
    let options = SessionOptions::headless(Size::new(10, 2)).with_input(termite::InputModes::NONE);
    let session = Session::open(options, Theme::default()).unwrap();
    assert_eq!(session.input_modes().unwrap(), termite::InputModes::NONE);
}

#[test]
fn key_presses_route_through_the_interaction_model() {
    let mut session = session();
    session.submit(Node::button(1, "OK", 7)).unwrap();
    session
        .inject_interaction(InteractionInput::key(KeySymbol::Tab))
        .unwrap();
    session
        .inject_interaction(InteractionInput::key(KeySymbol::Enter))
        .unwrap();
    let mut outcomes = Vec::new();
    while let Some(routed) = session.poll_interaction(Duration::ZERO).unwrap() {
        outcomes.push(routed.outcome);
    }
    assert_eq!(outcomes, [Event::Updated, Event::Action(7)]);
}

#[test]
fn renamed_roles_keep_their_wire_names() {
    assert_eq!(Role::AlertDialog.as_str(), "alertdialog");
    assert_eq!(Role::ListOption.as_str(), "option");
    assert_eq!(Role::Image.as_str(), "img");
    assert_eq!(
        serde_json::to_value(Role::ProgressBar).unwrap(),
        serde_json::json!("progressbar")
    );
}

#[test]
fn widget_accessibility_keeps_the_scene_role_names() {
    // A widget's role is the single accessibility role; the scene protocol
    // keeps its own names for the ten roles a `custom` node may report.
    for (name, role) in [
        ("generic", Role::Group),
        ("button", Role::Button),
        ("slider", Role::Slider),
        ("progress_bar", Role::ProgressBar),
        ("meter", Role::Meter),
        ("chart", Role::Figure),
        ("list", Role::List),
        ("table", Role::Table),
        ("image", Role::Image),
        ("text", Role::Text),
    ] {
        let json = serde_json::json!({ "role": name, "label": "x" });
        let accessibility: Accessibility = serde_json::from_value(json.clone()).unwrap();
        assert_eq!(accessibility.role, role, "{name}");
        assert_eq!(serde_json::to_value(&accessibility).unwrap(), json);
    }
    let missing: Accessibility = serde_json::from_value(serde_json::json!({})).unwrap();
    assert_eq!(missing, Accessibility::default());
    assert_eq!(missing.role, Role::Group);
    // The ARIA names are not scene role names.
    for name in ["group", "figure", "progressbar", "img", "checkbox"] {
        let error = serde_json::from_value::<Accessibility>(serde_json::json!({ "role": name }))
            .unwrap_err()
            .to_string();
        assert!(error.contains("unknown variant"), "{name}: {error}");
    }
    // Rust widgets may report any role.
    assert_eq!(
        serde_json::to_value(Accessibility::new(Role::Checkbox)).unwrap(),
        serde_json::json!({ "role": "checkbox" })
    );
}

#[test]
fn widget_accessibility_converts_to_an_override() {
    let accessible = Accessible::from(
        Accessibility::new(Role::Figure)
            .label("Traffic")
            .value("42"),
    );
    assert_eq!(accessible.role, Some(Role::Figure));
    assert_eq!(accessible.role_description.as_deref(), Some("chart"));
    assert_eq!(accessible.name.as_deref(), Some("Traffic"));
    assert_eq!(accessible.value_text.as_deref(), Some("42"));
}

#[test]
fn renamed_types_keep_one_name() {
    let direction: termite::bidi::TextDirection = TextDirection::Rtl;
    assert_eq!(direction, TextDirection::Rtl);
    let mut session = session();
    session.submit(Node::label(1, "hi")).unwrap();
    let _: RenderedFrame = session.draw().unwrap();
}

#[test]
fn builders_use_the_with_convention() {
    let mut session = session();
    session
        .set_stylesheet("#save.primary { color: #ff0000; }")
        .unwrap();
    session
        .submit(
            Node::button(1, "Save", 7)
                .with_id("save")
                .with_class("primary")
                .with_maximizable(false),
        )
        .unwrap();
    assert_eq!(session.query("#save.primary").unwrap(), [1]);
}

#[test]
fn terminals_report_their_fallback_row() {
    let tmux = TerminalInfo {
        term_program: Some("tmux".into()),
        ..TerminalInfo::default()
    };
    assert_eq!(tmux.fallback_row().name, "tmux");
    assert!(
        TerminalInfo {
            term_program: Some("ghostty".into()),
            ..TerminalInfo::default()
        }
        .fallback_row()
        .mode_2027
    );
}

#[test]
fn themes_are_built_and_read_through_methods() {
    let dark = Theme::built_in("dark").expect("a built-in palette");
    assert!(Theme::built_in("no-such-theme").is_none());
    let theme = Theme::default().with_button(dark.button());
    assert_eq!(theme.button(), dark.button());
    assert_eq!(theme.text(), Theme::default().text());
}

#[test]
fn json_values_display_as_rich_text() {
    let text = LogView::display_value(&serde_json::json!({"b": 1, "a": "x"}));
    let plain: String = text.spans.iter().map(|span| span.text.as_str()).collect();
    assert!(
        plain.find("\"a\"").unwrap() < plain.find("\"b\"").unwrap(),
        "{plain}"
    );
}
