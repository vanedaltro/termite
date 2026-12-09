//! The browser frame protocol's accessibility additions: the semantic tree
//! and announcements in frame responses, host preferences, the
//! reduced-motion flag and accessibility actions (feature `web`).
#![cfg(feature = "web")]

use std::time::Duration;

use serde_json::{Value, json};
use termite::{
    Choice, ChoiceItem, ChoiceKind, Error, Event, Node, Notification, Pane, PaneMode, RichText,
    RoutedInput, Session, Size, Theme, WidgetOutcome,
    accessibility::{ContrastPreference, HostPreferences, Politeness},
    browser::{BrowserPage, PageResponse},
};

const NOW: Duration = Duration::from_secs(10);
const TABS: u64 = 2;
const GENERAL: u64 = 10;
const ADVANCED: u64 = 20;
const MOTION: u64 = 11;
const THEME: u64 = 12;
const SAVE: u64 = 13;
const STATUS: u64 = 14;
const SAVE_ACTION: u64 = 7;

fn items(labels: &[&str]) -> Vec<ChoiceItem> {
    labels
        .iter()
        .enumerate()
        .map(|(index, label)| ChoiceItem::new(index as u64 + 1, *label))
        .collect()
}

fn scene() -> Node {
    let theme = Choice::new(ChoiceKind::Select, items(&["Dark", "Light", "Contrast"]), 3)
        .with_prompt("Theme");
    Node::column(
        1,
        vec![
            Node::panes(
                TABS,
                PaneMode::Tabs,
                vec![
                    Pane {
                        label: "General".into(),
                        node: Node::column(
                            GENERAL,
                            vec![
                                Node::widget(
                                    MOTION,
                                    termite::Widget::Choice(Choice::new(
                                        ChoiceKind::Checkbox,
                                        items(&["Reduce motion"]),
                                        1,
                                    )),
                                ),
                                Node::widget(THEME, termite::Widget::Choice(theme)),
                                Node::button(SAVE, "Save", SAVE_ACTION),
                            ],
                        ),
                    },
                    Pane {
                        label: "Advanced".into(),
                        node: Node::label(ADVANCED, "Nothing here"),
                    },
                ],
                Some(GENERAL),
            ),
            Node::label(STATUS, "Ready"),
        ],
    )
}

fn page() -> Result<BrowserPage, Error> {
    let mut session = Session::headless(Size::new(40, 12), Theme::default())?;
    session.set_title("Settings")?;
    session.submit(scene())?;
    session.focus(MOTION)?;
    Ok(BrowserPage::new(session).expect("a headless session paints into memory"))
}

fn packet(message: Value) -> Vec<u8> {
    json!({"version": 1, "message": message})
        .to_string()
        .into_bytes()
}

fn connect(extra: Value) -> Vec<u8> {
    let mut message = json!({"kind": "connect", "input": {"mouse": true, "paste": true, "focus": true, "key_phases": false}, "columns": 40, "rows": 12});
    for (name, value) in extra.as_object().expect("connect fields") {
        message[name] = value.clone();
    }
    packet(message)
}

fn key(key: Value) -> Vec<u8> {
    packet(json!({"kind": "input", "input": {"kind": "key", "key": key, "phase": "press"}}))
}

fn action(key: Value, action: &str) -> Vec<u8> {
    packet(json!({"kind": "accessibility_action", "key": key, "action": action}))
}

fn refresh() -> Vec<u8> {
    packet(json!({"kind": "refresh"}))
}

fn ignore(_: &mut Session, _: &RoutedInput) -> Result<(), Error> {
    Ok(())
}

fn frame(response: PageResponse) -> Value {
    match response {
        PageResponse::Frame(body) => serde_json::from_str(&body).expect("frame JSON"),
        other => panic!("expected a frame, got {other:?}"),
    }
}

fn node<'a>(tree: &'a Value, id: &str) -> &'a Value {
    tree["nodes"]
        .as_array()
        .expect("nodes")
        .iter()
        .find(|node| node["id"] == id)
        .unwrap_or_else(|| panic!("no node {id} in {tree:#}"))
}

/// Answer `message` and return the frame response.
fn send(page: &mut BrowserPage, message: &[u8]) -> Result<Value, Error> {
    Ok(frame(page.handle(message, NOW, ignore)?))
}

#[test]
fn a_client_without_the_mirror_gets_no_tree_and_derives_nothing() -> Result<(), Error> {
    let mut page = page()?;
    let payload = send(&mut page, &connect(json!({})))?;
    assert_eq!(payload["reduced_motion"], false);
    send(&mut page, &key(json!("tab")))?;
    page.session_mut().announce("Saved", Politeness::Polite)?;
    let payload = send(&mut page, &refresh())?;
    assert!(payload.get("accessibility").is_none(), "{payload:#}");
    assert!(payload.get("announcements").is_none(), "{payload:#}");
    assert_eq!(page.session().accessibility_derivations(), 0);
    Ok(())
}

#[test]
fn the_tree_is_sent_on_connect_and_again_only_when_it_changes() -> Result<(), Error> {
    let mut page = page()?;
    let payload = send(&mut page, &connect(json!({"accessibility": true})))?;
    let tree = &payload["accessibility"];
    assert_eq!(tree["revision"], 1);
    assert_eq!(tree["focus"], MOTION);
    assert_eq!(node(tree, "screen")["name"], "Settings");
    assert_eq!(node(tree, "2")["role"], "tablist");
    assert_eq!(node(tree, "2:10")["states"]["selected"], true);
    assert_eq!(node(tree, "11")["role"], "checkbox");
    assert_eq!(node(tree, "11")["name"], "Reduce motion");
    assert_eq!(node(tree, "11")["states"]["checked"], false);
    assert_eq!(node(tree, "12")["role"], "combobox");
    assert_eq!(node(tree, "13")["role"], "button");
    assert_eq!(node(tree, "13")["bounds"].as_array().map(Vec::len), Some(4));
    assert_eq!(tree["active"], "11");
    // An unchanged screen sends no tree.
    for _ in 0..2 {
        let payload = send(&mut page, &refresh())?;
        assert!(payload.get("accessibility").is_none(), "{payload:#}");
    }
    // Tab moves focus: a new revision with the new active node.
    let payload = send(&mut page, &key(json!("tab")))?;
    let tree = &payload["accessibility"];
    assert_eq!(tree["revision"], 2);
    assert_eq!(tree["active"], "12");
    assert_eq!(node(tree, "12")["states"]["focused"], true);
    Ok(())
}

#[test]
fn announcements_reach_the_next_frame_once() -> Result<(), Error> {
    let mut page = page()?;
    send(&mut page, &connect(json!({"accessibility": true})))?;
    page.session_mut().announce("Saved", Politeness::Polite)?;
    page.session_mut().notify(
        Notification::new(RichText::plain("Disk full"))
            .with_severity(termite::NotificationSeverity::Error)
            .with_timeout(Duration::from_secs(30)),
    )?;
    let payload = send(&mut page, &refresh())?;
    assert_eq!(
        payload["announcements"],
        json!([
            {"text": "Saved", "politeness": "polite"},
            {"text": "Error: Disk full", "politeness": "assertive"},
        ])
    );
    let payload = send(&mut page, &refresh())?;
    assert!(payload.get("announcements").is_none(), "{payload:#}");
    Ok(())
}

#[test]
fn the_frame_response_carries_the_reduced_motion_flag() -> Result<(), Error> {
    let mut page = page()?;
    assert_eq!(
        send(&mut page, &connect(json!({})))?["reduced_motion"],
        false
    );
    page.session_mut().set_reduced_motion(true)?;
    let payload = send(&mut page, &refresh())?;
    assert_eq!(payload["reduced_motion"], true);
    // The flag changes without a new frame.
    assert_eq!(payload["frame"], Value::Null);
    Ok(())
}

#[test]
fn host_preferences_arrive_on_connect_and_on_change() -> Result<(), Error> {
    let mut page = page()?;
    assert_eq!(
        page.session().host_preferences(),
        HostPreferences::default()
    );
    // Before connect, a preferences packet is refused like any input.
    let early = packet(json!({"kind": "preferences", "preferences": {"reduced_motion": true}}));
    assert!(matches!(
        page.handle(&early, NOW, ignore)?,
        PageResponse::Rejected { status: 409, .. }
    ));
    send(
        &mut page,
        &connect(
            json!({"preferences": {"reduced_motion": true, "contrast": "more", "forced_colors": false}}),
        ),
    )?;
    assert_eq!(
        page.session().host_preferences(),
        HostPreferences::new(true, ContrastPreference::More, false)
    );
    // Recording a preference does not apply it.
    assert!(!page.session().reduced_motion()?);
    send(
        &mut page,
        &packet(
            json!({"kind": "preferences", "preferences": {"contrast": "less", "forced_colors": true}}),
        ),
    )?;
    assert_eq!(
        page.session().host_preferences(),
        HostPreferences::new(false, ContrastPreference::Less, true)
    );
    let unknown = packet(json!({"kind": "preferences", "preferences": {"motion": "less"}}));
    assert!(matches!(
        page.handle(&unknown, NOW, ignore)?,
        PageResponse::Rejected { status: 400, .. }
    ));
    Ok(())
}

#[test]
fn activate_presses_a_button_through_the_applications_dispatch() -> Result<(), Error> {
    let mut page = page()?;
    send(&mut page, &connect(json!({"accessibility": true})))?;
    let mut actions = Vec::new();
    let payload = frame(
        page.handle(&action(json!("13"), "activate"), NOW, |_, routed| {
            actions.push(routed.outcome.clone());
            Ok(())
        })?,
    );
    assert_eq!(actions, vec![Event::Action(SAVE_ACTION)]);
    assert_eq!(payload["routed"]["target"], SAVE);
    assert_eq!(payload["accessibility"]["active"], "13");
    // A component key works as well as a node id.
    let mut actions = Vec::new();
    page.handle(&action(json!(SAVE), "activate"), NOW, |_, routed| {
        actions.push(routed.outcome.clone());
        Ok(())
    })?;
    assert_eq!(actions, vec![Event::Action(SAVE_ACTION)]);
    Ok(())
}

#[test]
fn activate_toggles_a_checkbox() -> Result<(), Error> {
    let mut page = page()?;
    send(&mut page, &connect(json!({"accessibility": true})))?;
    let mut chosen = Vec::new();
    let payload = frame(
        page.handle(&action(json!("11"), "activate"), NOW, |session, _| {
            while let Some(event) = session.poll_widget()? {
                if let WidgetOutcome::Chosen { selected, .. } = event.outcome {
                    chosen.push((event.key, selected));
                }
            }
            Ok(())
        })?,
    );
    assert_eq!(chosen, vec![(MOTION, vec![1])]);
    assert_eq!(
        node(&payload["accessibility"], "11")["states"]["checked"],
        true
    );
    Ok(())
}

#[test]
fn expand_and_collapse_open_and_close_a_select() -> Result<(), Error> {
    let mut page = page()?;
    let payload = send(&mut page, &connect(json!({"accessibility": true})))?;
    assert_eq!(
        node(&payload["accessibility"], "12")["states"]["expanded"],
        false
    );
    let payload = send(&mut page, &action(json!("12"), "expand"))?;
    let tree = &payload["accessibility"];
    assert_eq!(tree["focus"], THEME);
    assert_eq!(node(tree, "12")["states"]["expanded"], true);
    // Expanding an expanded select changes nothing.
    let payload = send(&mut page, &action(json!("12"), "expand"))?;
    assert!(payload.get("accessibility").is_none(), "{payload:#}");
    let payload = send(&mut page, &action(json!("12"), "collapse"))?;
    assert_eq!(
        node(&payload["accessibility"], "12")["states"]["expanded"],
        false
    );
    Ok(())
}

#[test]
fn select_on_a_tab_steps_the_tab_strip_to_it() -> Result<(), Error> {
    let mut page = page()?;
    send(&mut page, &connect(json!({"accessibility": true})))?;
    let payload = send(&mut page, &action(json!("2:20"), "select"))?;
    let tree = &payload["accessibility"];
    assert_eq!(tree["focus"], TABS);
    assert_eq!(node(tree, "2:20")["states"]["selected"], true);
    assert_eq!(node(tree, "2:10")["states"]["selected"], false);
    assert_eq!(page.session().active_pane(TABS)?, Some(ADVANCED));
    let payload = send(&mut page, &action(json!("2:10"), "select"))?;
    assert_eq!(
        node(&payload["accessibility"], "2:10")["states"]["selected"],
        true
    );
    Ok(())
}

#[test]
fn unknown_and_unfocusable_nodes_are_ignored() -> Result<(), Error> {
    let mut page = page()?;
    send(&mut page, &connect(json!({"accessibility": true})))?;
    for target in [json!("999"), json!(999), json!("screen"), json!("14")] {
        let payload = send(&mut page, &action(target.clone(), "activate"))?;
        assert_eq!(payload["routed"], Value::Null, "{target}");
        assert_eq!(page.session().focused_key(), Some(MOTION), "{target}");
    }
    let unknown = packet(json!({"kind": "accessibility_action", "key": "11", "action": "scroll"}));
    assert!(matches!(
        page.handle(&unknown, NOW, ignore)?,
        PageResponse::Rejected { status: 400, .. }
    ));
    Ok(())
}
