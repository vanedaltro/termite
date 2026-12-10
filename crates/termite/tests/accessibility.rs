//! The semantic accessibility tree: derivation, the built-in mapping of
//! every component kind, overrides, events, announcements and the linear
//! screen-reader text.

use std::{fs, path::PathBuf, time::Duration};

use serde_json::{Value, json};
use termite::accessibility::{AccessibilityEvent, Accessible, Live, Politeness, Role};
use termite::immediate::{Buffer, CellStyle};
use termite::widget_api::{self, Accessibility, CustomWidget, RenderContext, WidgetHandle};
use termite::{
    InteractionInput, KeyPhase, KeySymbol, Modifiers, Node, Notification, NotificationSeverity,
    Rect, RichText, Session, Size, Theme,
};

#[allow(dead_code, unused_imports)]
#[path = "../examples/gallery.rs"]
mod gallery;

fn session(columns: u16, rows: u16) -> Session {
    Session::headless(Size::new(columns, rows), Theme::default()).unwrap()
}

fn execute(session: &mut Session, request: Value) -> Value {
    termite::document::execute(session, &request.to_string())
        .unwrap_or_else(|error| panic!("{request}: {error}"))
}

fn submit(session: &mut Session, root: Value) {
    execute(session, json!({"op": "submit", "root": root}));
}

fn tree(session: &mut Session) -> Value {
    execute(
        session,
        json!({"op": "accessibility_tree", "bounds": false}),
    )
}

/// The node with `id`, which must exist.
fn node(tree: &Value, id: &str) -> Value {
    tree["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|node| node["id"] == id)
        .cloned()
        .unwrap_or_else(|| panic!("no node {id} in {tree}"))
}

fn has_node(tree: &Value, id: &str) -> bool {
    tree["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .any(|node| node["id"] == id)
}

fn children(tree: &Value, id: &str) -> Vec<Value> {
    tree["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|node| node["parent"] == id)
        .cloned()
        .collect()
}

/// The single-component scene `component` and its semantic node.
fn mapped(component: Value) -> Value {
    let mut session = session(60, 12);
    let key = component["key"].as_u64().unwrap();
    submit(&mut session, component);
    node(&tree(&mut session), &key.to_string())
}

fn press(session: &mut Session, key: KeySymbol) {
    session
        .inject_interaction(InteractionInput::Key {
            key,
            phase: KeyPhase::Press,
            modifiers: Modifiers::default(),
        })
        .unwrap();
    session.poll_interaction(Duration::ZERO).unwrap();
}

fn events(session: &mut Session) -> Value {
    execute(session, json!({"op": "accessibility_events"}))
}

#[test]
fn layout_containers_fold_into_the_screen_root() {
    let mut session = session(40, 6);
    submit(
        &mut session,
        json!({"kind": "column", "key": 1, "children": [{"kind": "row", "key": 2, "children": [
            {"kind": "choice", "key": 3, "control": "checkbox", "items": [{"key": 1, "label": "Accept"}]},
            {"kind": "button", "key": 4, "text": "Save", "action": 1}]}]}),
    );
    let tree = tree(&mut session);
    let root = node(&tree, "screen");
    assert_eq!(root["role"], "application");
    assert_eq!(root["name"], "Termite");
    let kids = children(&tree, "screen");
    assert_eq!(kids.len(), 2, "{tree}");
    assert_eq!(
        (kids[0]["role"].as_str(), kids[0]["name"].as_str()),
        (Some("checkbox"), Some("Accept"))
    );
    assert_eq!(
        (kids[1]["role"].as_str(), kids[1]["name"].as_str()),
        (Some("button"), Some("Save"))
    );
    assert!(!has_node(&tree, "1") && !has_node(&tree, "2"));
    assert_eq!(tree["focus"], 3);
    assert_eq!(tree["active"], "3");
    assert_eq!(kids[0]["states"]["focused"], true);
    // Bounds are reported unless the request leaves them out.
    let full = execute(&mut session, json!({"op": "accessibility_tree"}));
    assert_eq!(node(&full, "4")["bounds"], json!([20, 0, 20, 1]));
}

#[test]
fn a_modal_screen_hides_the_screen_beneath() {
    let mut session = session(40, 8);
    submit(
        &mut session,
        json!({"kind": "row", "key": 1, "children": [
            {"kind": "button", "key": 2, "text": "One", "action": 1},
            {"kind": "button", "key": 3, "text": "Two", "action": 2},
            {"kind": "button", "key": 4, "text": "Three", "action": 3}]}),
    );
    execute(
        &mut session,
        json!({"op": "push_screen", "name": "Confirm",
               "screen": {"modal": {"bounds": {"x": 5, "y": 2, "width": 20, "height": 3}}},
               "root": {"kind": "button", "key": 10, "text": "OK", "action": 9}}),
    );
    let tree = tree(&mut session);
    let root = node(&tree, "screen");
    assert_eq!(root["role"], "dialog");
    assert_eq!(root["name"], "Confirm");
    assert_eq!(root["states"]["modal"], true);
    for key in ["2", "3", "4"] {
        assert!(!has_node(&tree, key), "{tree}");
    }
    assert_eq!(node(&tree, "10")["name"], "OK");
}

#[test]
fn a_tree_item_reports_its_level_and_position() {
    let mut session = session(30, 8);
    submit(
        &mut session,
        json!({"kind": "tree", "key": 1, "rows": 6, "expanded": [10], "entries": [
            {"key": 10, "label": "Root", "children": {"branch": [
                {"key": 11, "label": "First"}, {"key": 12, "label": "Second"}, {"key": 13, "label": "Third"}]}}]}),
    );
    session.draw().unwrap();
    press(&mut session, KeySymbol::Down);
    press(&mut session, KeySymbol::Down);
    let tree = tree(&mut session);
    assert_eq!(node(&tree, "1")["role"], "tree");
    let root = node(&tree, "1:10");
    assert_eq!(root["states"]["expanded"], true);
    assert_eq!(root["level"], 1);
    let second = node(&tree, "1:12");
    assert_eq!(second["role"], "treeitem");
    assert_eq!(second["name"], "Second");
    assert_eq!(second["level"], 2);
    assert_eq!(second["position"], json!([2, 3]));
    assert_eq!(second["states"]["selected"], true);
    assert_eq!(second["states"]["focused"], true);
    assert_eq!(tree["active"], "1:12");
    assert_eq!(node(&tree, "1")["relations"]["active_descendant"], "1:12");
    assert!(node(&tree, "1:11")["states"].get("expanded").is_none());
}

#[test]
fn a_large_table_exposes_only_its_arranged_rows() {
    let mut session = session(40, 21);
    let rows: Vec<Value> = (0..100_000)
        .map(|index| json!({"key": index + 1, "cells": {"1": format!("row {index}"), "2": "x"}}))
        .collect();
    submit(
        &mut session,
        json!({"kind": "table", "key": 1, "options": {"height": 21},
               "columns": [{"key": 1, "header": "Name", "width": 10}, {"key": 2, "header": "Flag", "width": 4}],
               "rows": rows}),
    );
    let tree = tree(&mut session);
    assert_eq!(node(&tree, "1")["role"], "grid");
    let body: Vec<Value> = children(&tree, "1")
        .into_iter()
        .filter(|row| row["role"] == "row" && row.get("position").is_some())
        .collect();
    assert_eq!(body.len(), 20);
    for (index, row) in body.iter().enumerate() {
        assert_eq!(row["position"], json!([index + 1, 100_000]));
    }
    let header = node(&tree, "1:header");
    assert_eq!(children(&tree, "1:header").len(), 2, "{header}");
    assert_eq!(node(&tree, "1:header:1")["role"], "columnheader");
    assert_eq!(node(&tree, "1:header:1")["name"], "Name");
    assert_eq!(node(&tree, "1:1:1")["role"], "gridcell");
    assert_eq!(node(&tree, "1:1:1")["name"], "row 0");
    assert_eq!(tree["active"], "1:1:1");
    assert!(tree["nodes"].as_array().unwrap().len() < 100);
}

#[test]
fn a_session_without_a_consumer_derives_nothing() {
    let mut session = session(30, 4);
    submit(
        &mut session,
        json!({"kind": "column", "key": 1, "children": [{"kind": "label", "key": 2, "text": "a"},
            {"kind": "button", "key": 3, "text": "Go", "action": 1}]}),
    );
    for index in 0..5 {
        execute(
            &mut session,
            json!({"op": "update", "changes": [{"key": 2, "property": "text", "value": index.to_string()}]}),
        );
        session.draw().unwrap();
        press(&mut session, KeySymbol::Tab);
        session.draw().unwrap();
    }
    session
        .notify(Notification::new(RichText::plain("hello")).with_title("Note"))
        .unwrap();
    session.draw().unwrap();
    assert_eq!(session.accessibility_derivations(), 0);
    assert!(!session.accessibility_retained());

    // A query derives the tree once without keeping it.
    session.accessibility_tree().unwrap();
    assert_eq!(session.accessibility_derivations(), 1);
    assert!(!session.accessibility_retained());
    session.draw().unwrap();
    assert_eq!(session.accessibility_derivations(), 1);

    // An events consumer keeps it and compares painted frames.
    assert_eq!(session.poll_accessibility_event().unwrap(), None);
    assert!(session.accessibility_retained());
    let before = session.accessibility_derivations();
    execute(
        &mut session,
        json!({"op": "update", "changes": [{"key": 2, "property": "text", "value": "changed"}]}),
    );
    session.draw().unwrap();
    assert!(session.accessibility_derivations() > before);
    session.stop_accessibility_events().unwrap();
    assert!(!session.accessibility_retained());
}

#[test]
fn choice_kinds_map_to_aria_roles() {
    let mut session = session(60, 20);
    submit(
        &mut session,
        json!({"kind": "column", "key": 1, "children": [
            {"kind": "choice", "key": 2, "control": "checkbox", "items": [{"key": 1, "label": "Bold"}], "selected": [1]},
            {"kind": "choice", "key": 3, "control": "switch", "items": [{"key": 1, "label": "Wi-Fi"}]},
            {"kind": "choice", "key": 4, "control": "radio", "rows": 2, "items": [{"key": 1, "label": "Left"}, {"key": 2, "label": "Right"}], "selected": [2]},
            {"kind": "choice", "key": 5, "control": "select", "prompt": "Theme", "items": [{"key": 1, "label": "dark"}, {"key": 2, "label": "light"}], "selected": [1]},
            {"kind": "choice", "key": 6, "control": "multi_select", "rows": 3, "items": [{"key": 1, "label": "A"}, {"key": 2, "label": "B"}, {"key": 3, "label": "C"}], "selected": [1, 3]},
            {"kind": "choice", "key": 7, "control": "options", "rows": 2, "items": [{"key": 1, "label": "X"}, {"key": 9, "separator": true}, {"key": 2, "label": "Y"}]}]}),
    );
    let tree = tree(&mut session);
    let checkbox = node(&tree, "2");
    assert_eq!(
        (checkbox["role"].as_str(), checkbox["name"].as_str()),
        (Some("checkbox"), Some("Bold"))
    );
    assert_eq!(checkbox["states"]["checked"], true);
    let switch = node(&tree, "3");
    assert_eq!(
        (switch["role"].as_str(), switch["name"].as_str()),
        (Some("switch"), Some("Wi-Fi"))
    );
    assert_eq!(switch["states"]["checked"], false);
    assert_eq!(node(&tree, "4")["role"], "radiogroup");
    let radios = children(&tree, "4");
    assert_eq!(radios.len(), 2);
    assert_eq!(radios[0]["role"], "radio");
    assert_eq!(radios[0]["states"]["checked"], false);
    assert_eq!(radios[1]["states"]["checked"], true);
    assert_eq!(radios[1]["position"], json!([2, 2]));
    let select = node(&tree, "5");
    assert_eq!(
        (select["role"].as_str(), select["name"].as_str()),
        (Some("combobox"), Some("Theme"))
    );
    assert_eq!(select["states"]["expanded"], false);
    assert_eq!(select["value"]["text"], "dark");
    let multi = node(&tree, "6");
    assert_eq!(multi["role"], "listbox");
    assert_eq!(multi["states"]["multiselectable"], true);
    let selected: Vec<bool> = children(&tree, "6")
        .iter()
        .map(|option| option["states"]["selected"].as_bool().unwrap())
        .collect();
    assert_eq!(selected, [true, false, true]);
    let options = children(&tree, "7");
    assert_eq!(options.len(), 2, "separators are not options");
    assert_eq!(options[1]["position"], json!([2, 2]));

    // An expanded select exposes its menu as a listbox it controls.
    execute(&mut session, json!({"op": "focus", "key": 5}));
    press(&mut session, KeySymbol::Enter);
    let tree = crate::tree(&mut session);
    let select = node(&tree, "5");
    assert_eq!(select["states"]["expanded"], true);
    assert_eq!(select["relations"]["controls"], json!(["5:menu"]));
    assert_eq!(node(&tree, "5:menu")["role"], "listbox");
    assert_eq!(children(&tree, "5:menu").len(), 2);
}

#[test]
fn tabs_report_the_selected_tab_and_control_the_panel() {
    let mut session = session(40, 6);
    submit(
        &mut session,
        json!({"kind": "panes", "key": 1, "mode": "tabs", "active": 20, "items": [
            {"label": "One", "node": {"kind": "label", "key": 10, "text": "first"}},
            {"label": "Two", "node": {"kind": "label", "key": 20, "text": "second"}},
            {"label": "Three", "node": {"kind": "label", "key": 30, "text": "third"}}]}),
    );
    let tree = tree(&mut session);
    assert_eq!(node(&tree, "1")["role"], "tablist");
    let tabs = children(&tree, "1");
    let names: Vec<&str> = tabs
        .iter()
        .map(|tab| tab["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["One", "Two", "Three"]);
    assert!(tabs.iter().all(|tab| tab["role"] == "tab"));
    assert_eq!(tabs[1]["states"]["selected"], true);
    assert_eq!(tabs[0]["states"]["selected"], false);
    assert_eq!(tabs[1]["position"], json!([2, 3]));
    assert_eq!(tabs[1]["relations"]["controls"], json!(["1:panel"]));
    let panel = node(&tree, "1:panel");
    assert_eq!(panel["role"], "tabpanel");
    assert_eq!(panel["name"], "Two");
    assert_eq!(panel["parent"], "screen");
    assert_eq!(node(&tree, "20")["parent"], "1:panel");
    assert!(!has_node(&tree, "10"));
}

#[test]
fn collapsible_and_switcher_panes_map_to_buttons_and_groups() {
    let collapsible = {
        let mut session = session(40, 6);
        submit(
            &mut session,
            json!({"kind": "panes", "key": 1, "mode": "collapsible", "active": 10, "items": [
                {"label": "Details", "node": {"kind": "label", "key": 10, "text": "body"}}]}),
        );
        tree(&mut session)
    };
    let button = node(&collapsible, "1");
    assert_eq!(
        (button["role"].as_str(), button["name"].as_str()),
        (Some("button"), Some("Details"))
    );
    assert_eq!(button["states"]["expanded"], true);
    assert_eq!(button["relations"]["controls"], json!(["1:panel"]));
    assert_eq!(node(&collapsible, "1:panel")["role"], "region");
    assert_eq!(node(&collapsible, "10")["parent"], "1:panel");

    let switcher = mapped(
        json!({"kind": "panes", "key": 1, "mode": "switcher", "active": 10, "items": [
        {"label": "Main", "node": {"kind": "label", "key": 10, "text": "body"}}]}),
    );
    assert_eq!(
        (switcher["role"].as_str(), switcher["name"].as_str()),
        (Some("group"), Some("Main"))
    );
}

#[test]
fn a_chart_is_described_not_drawn() {
    let mut session = session(60, 14);
    submit(
        &mut session,
        json!({"kind": "chart", "key": 1, "border_title": [{"text": "CPU"}], "presentation": {
            "rows": 10, "x": {"min": 0, "max": 10}, "y": {"min": 0, "max": 100},
            "datasets": [
                {"name": "user", "kind": "line", "points": [{"x": 0, "y": 10}, {"x": 10, "y": 40}]},
                {"name": "system", "kind": "line", "points": [{"x": 0, "y": 5}, {"x": 10, "y": 15}]}]}}),
    );
    let tree = tree(&mut session);
    let chart = node(&tree, "1");
    assert_eq!(chart["role"], "figure");
    assert_eq!(chart["role_description"], "chart");
    assert_eq!(chart["name"], "CPU");
    assert_eq!(
        chart["description"],
        "2 series: user, system; x from 0 to 10; y from 0 to 100; latest user 40, system 15"
    );
    let text = tree.to_string();
    assert!(
        !text
            .chars()
            .any(|c| ('\u{2800}'..='\u{28ff}').contains(&c)
                || ('\u{2580}'..='\u{259f}').contains(&c)),
        "{text}"
    );
}

#[test]
fn every_component_kind_has_a_built_in_mapping() {
    let check = |component: Value, role: &str, name: Option<&str>| {
        let semantic = mapped(component.clone());
        assert_eq!(semantic["role"], role, "{component} -> {semantic}");
        assert_eq!(semantic["name"].as_str(), name, "{component} -> {semantic}");
        semantic
    };
    check(
        json!({"kind": "label", "key": 1, "text": "Hello"}),
        "text",
        Some("Hello"),
    );
    check(
        json!({"kind": "rich_text", "key": 1, "spans": [{"text": "Rich "}, {"text": "text"}]}),
        "text",
        Some("Rich text"),
    );
    check(
        json!({"kind": "markup", "key": 1, "source": "[bold]Marked[/] up"}),
        "text",
        Some("Marked up"),
    );
    let header = check(
        json!({"kind": "header", "key": 1}),
        "banner",
        Some("Termite"),
    );
    assert!(header.get("description").is_none());
    let footer = {
        let mut session = session(60, 4);
        execute(
            &mut session,
            json!({"op": "bind_key", "scope": "global", "binding": {
            "shortcut": {"key": "escape"}, "label": "Quit", "action": 9}}),
        );
        submit(&mut session, json!({"kind": "footer", "key": 1}));
        tree(&mut session)
    };
    assert_eq!(node(&footer, "1")["role"], "toolbar");
    assert_eq!(node(&footer, "1")["name"], "Keys");
    let hint = &children(&footer, "1")[0];
    assert_eq!(
        (hint["role"].as_str(), hint["name"].as_str()),
        (Some("button"), Some("Quit"))
    );
    assert_eq!(hint["description"], "Escape");
    check(
        json!({"kind": "key_panel", "key": 1, "rows": 3}),
        "toolbar",
        Some("Keys"),
    );
    check(
        json!({"kind": "help_panel", "key": 1, "rows": 3}),
        "region",
        Some("Help"),
    );
    let button = check(
        json!({"kind": "button", "key": 1, "text": "Go", "action": 1, "disabled": true}),
        "button",
        Some("Go"),
    );
    assert_eq!(button["states"]["disabled"], true);
    let field = check(
        json!({"kind": "editor", "key": 1, "mode": "field", "value": "abc",
               "options": {"placeholder": "Email", "validators": [{"kind": "required"}]}}),
        "textbox",
        Some("Email"),
    );
    assert_eq!(field["value"]["text"], "abc");
    assert_eq!(field["states"]["required"], true);
    assert!(field["states"].get("multiline").is_none());
    let masked = check(
        json!({"kind": "editor", "key": 1, "mode": "field", "value": "secret", "options": {"mask": "*"}}),
        "textbox",
        None,
    );
    assert_eq!(masked["value"]["text"], "******");
    let area = check(
        json!({"kind": "editor", "key": 1, "mode": "document", "value": "a\nbc", "rows": 3}),
        "textbox",
        None,
    );
    assert_eq!(area["states"]["multiline"], true);
    assert_eq!(area["description"], "line 2, column 3");
    let list = {
        let mut session = session(30, 6);
        submit(
            &mut session,
            json!({"kind": "choice", "key": 1, "control": "list", "rows": 4, "items": [
            {"key": 5, "children": [{"kind": "label", "key": 11, "text": "Alpha"}, {"kind": "label", "key": 12, "text": "first"}]},
            {"key": 6, "children": [{"kind": "label", "key": 21, "text": "Beta"}]}]}),
        );
        tree(&mut session)
    };
    assert_eq!(node(&list, "1")["role"], "listbox");
    let option = node(&list, "1:5");
    assert_eq!(
        (option["role"].as_str(), option["name"].as_str()),
        (Some("option"), Some("Alpha first"))
    );
    assert_eq!(option["position"], json!([1, 2]));
    let calendar = check(
        json!({"kind": "calendar", "key": 1, "date": {"year": 2024, "month": 2, "day": 29}}),
        "grid",
        Some("February 2024"),
    );
    assert_eq!(calendar["role_description"], "calendar");
    assert_eq!(calendar["value"]["text"], "2024-02-29");
    let split = {
        let mut session = session(40, 6);
        submit(
            &mut session,
            json!({"kind": "split", "key": 1, "orientation": "horizontal", "panes": [
            {"node": {"kind": "label", "key": 2, "text": "Left"}, "size": {"cells": 10}},
            {"node": {"kind": "label", "key": 3, "text": "Right"}}]}),
        );
        tree(&mut session)
    };
    let divider = node(&split, "1");
    assert_eq!(
        (divider["role"].as_str(), divider["name"].as_str()),
        (Some("separator"), Some("Split"))
    );
    assert_eq!(divider["orientation"], "vertical");
    assert_eq!(divider["value"]["now"], 10.0);
    assert_eq!(divider["value"]["max"], 40.0);
    assert_eq!(node(&split, "2")["parent"], "screen");
    let progress = check(
        json!({"kind": "progress_bar", "key": 1, "progress": 3, "total": 4}),
        "progressbar",
        None,
    );
    assert_eq!(
        progress["value"],
        json!({"text": "75%", "now": 3.0, "min": 0.0, "max": 4.0})
    );
    let busy = check(
        json!({"kind": "progress_bar", "key": 1, "phase": 2}),
        "progressbar",
        None,
    );
    assert_eq!(busy["states"]["busy"], true);
    assert!(busy.get("value").is_none());
    let gauge = check(
        json!({"kind": "line_gauge", "key": 1, "position": 1, "total": 4, "label": [{"text": "Disk"}]}),
        "progressbar",
        Some("Disk"),
    );
    assert_eq!(gauge["value"]["text"], "25%");
    check(
        json!({"kind": "digits", "key": 1, "value": -42}),
        "text",
        Some("-42"),
    );
    check(
        json!({"kind": "digits", "key": 1, "text": "12:30"}),
        "text",
        Some("12:30"),
    );
    check(
        json!({"kind": "big_text", "key": 1, "text": "10:42"}),
        "text",
        Some("10:42"),
    );
    let sparkline = check(
        json!({"kind": "sparkline", "key": 1, "samples": [0, 6, 8, 12], "columns": 4, "presentation": {"rows": 1}}),
        "figure",
        None,
    );
    assert_eq!(
        sparkline["description"],
        "sparkline, 4 samples, from 0 to 12, latest 12"
    );
    let bars = check(
        json!({"kind": "bar_chart", "key": 1, "rows": 6, "categories": ["Mon"], "series": [{"name": "read", "values": [2]}]}),
        "figure",
        None,
    );
    assert_eq!(bars["description"], "bar chart");
    let pie = check(
        json!({"kind": "pie", "key": 1, "rows": 6, "slices": [{"label": "CPU", "value": 3}, {"label": "IO", "value": 1}]}),
        "figure",
        None,
    );
    assert_eq!(pie["description"], "pie chart: CPU 75%, IO 25%");
    let chart = check(
        json!({"kind": "chart", "key": 1, "chart": {"x": {"min": 0, "max": 10}, "y": {"min": 0, "max": 5}, "rows": 4,
        "series": [{"name": "Trend", "kind": "line", "points": [{"x": 1, "y": 2}]}]}}),
        "figure",
        None,
    );
    assert_eq!(
        chart["description"],
        "1 series: Trend; x from 0 to 10; y from 0 to 5; latest Trend 2"
    );
    let log = {
        let mut session = session(30, 4);
        submit(
            &mut session,
            json!({"kind": "log", "key": 1, "limit": 4, "rows": 2, "follow_tail": true}),
        );
        execute(
            &mut session,
            json!({"op": "append_log", "key": 1, "spans": [{"text": "started"}]}),
        );
        node(&tree(&mut session), "1")
    };
    assert_eq!(log["role"], "log");
    assert_eq!(log["live"], "polite");
    assert_eq!(log["value"]["text"], "started");
    check(
        json!({"kind": "markdown_viewer", "key": 1, "rows": 2, "source": "# Hi", "border_title": [{"text": "Notes"}]}),
        "document",
        Some("Notes"),
    );
    check(
        json!({"kind": "drawing", "key": 1, "columns": 4, "rows": 1, "commands": [], "border_title": [{"text": "Map"}]}),
        "img",
        Some("Map"),
    );
    check(
        json!({"kind": "canvas", "key": 1, "commands": [{"x": 0, "y": 0, "text": "x", "style": {}}], "tooltip": [{"text": "Sketch"}]}),
        "img",
        Some("Sketch"),
    );
    let separator = check(json!({"kind": "separator", "key": 1}), "separator", None);
    assert_eq!(separator["orientation"], "horizontal");
    let rule = check(
        json!({"kind": "rule", "key": 1, "orientation": "vertical"}),
        "separator",
        None,
    );
    assert_eq!(rule["orientation"], "vertical");
    check(
        json!({"kind": "placeholder", "key": 1, "text": "Empty"}),
        "text",
        Some("Empty"),
    );
    let welcome = check(
        json!({"kind": "welcome", "key": 1, "title": "Termite", "subtitle": "Build a TUI"}),
        "text",
        Some("Termite"),
    );
    assert_eq!(welcome["description"], "Build a TUI");
    let loading = check(
        json!({"kind": "loading_indicator", "key": 1}),
        "status",
        Some("Loading"),
    );
    assert_eq!(loading["states"]["busy"], true);
    let custom = check(
        json!({"kind": "custom", "key": 1, "widget": "knob", "columns": 5, "rows": 1, "can_focus": true,
               "accessibility": {"role": "slider", "label": "Volume", "value": "3"}, "commands": []}),
        "slider",
        Some("Volume"),
    );
    assert_eq!(custom["value"]["text"], "3");
    assert_eq!(custom["states"]["focusable"], true);
    let named_scroll = {
        let mut session = session(30, 6);
        submit(
            &mut session,
            json!({"kind": "scroll", "key": 1, "columns": 20, "rows": 3, "border_title": [{"text": "Logs"}],
            "content": {"kind": "label", "key": 2, "text": "line"}}),
        );
        tree(&mut session)
    };
    assert_eq!(node(&named_scroll, "1")["role"], "region");
    assert_eq!(node(&named_scroll, "2")["parent"], "1");
    // Unnamed images, glyph-only text and layout containers fold away.
    let mut session = session(30, 6);
    submit(
        &mut session,
        json!({"kind": "column", "key": 1, "children": [
        {"kind": "sparkline", "key": 5, "samples": [0, 6, 8, 12], "columns": 4},
        {"kind": "label", "key": 6, "text": "CPU ▁▄▅█ 12"},
        {"kind": "drawing", "key": 2, "columns": 4, "rows": 1, "commands": []},
        {"kind": "row", "key": 3, "border_title": [{"text": "Group"}], "children": [{"kind": "label", "key": 4, "text": "x"}]}]}),
    );
    let tree = tree(&mut session);
    assert!(!has_node(&tree, "1") && !has_node(&tree, "2") && !has_node(&tree, "5"));
    assert_eq!(node(&tree, "6")["name"], "CPU 12");
    assert_eq!(node(&tree, "3")["role"], "group");
    assert_eq!(node(&tree, "4")["parent"], "3");
}

#[test]
fn names_fall_back_to_titles_tooltips_and_help() {
    let semantic = mapped(
        json!({"kind": "choice", "key": 1, "control": "radio", "rows": 2,
        "border_title": [{"text": "Align"}], "border_subtitle": [{"text": "text alignment"}],
        "items": [{"key": 1, "label": "Left"}]}),
    );
    assert_eq!(semantic["name"], "Align");
    assert_eq!(semantic["description"], "text alignment");
    let semantic = mapped(
        json!({"kind": "drawing", "key": 1, "columns": 2, "rows": 1, "commands": [],
        "tooltip": [{"text": "Tip"}], "help": "Help text"}),
    );
    assert_eq!(semantic["name"], "Tip");
    assert_eq!(semantic["description"], "Help text");
    let semantic = mapped(
        json!({"kind": "drawing", "key": 1, "columns": 2, "rows": 1, "commands": [], "help": "Only help"}),
    );
    assert_eq!(semantic["name"], "Only help");
    assert!(semantic.get("description").is_none());
    let semantic = mapped(
        json!({"kind": "button", "key": 1, "text": "Go", "action": 1, "tooltip": [{"text": "Start the run"}]}),
    );
    assert_eq!(semantic["name"], "Go");
    assert_eq!(semantic["description"], "Start the run");
}

#[test]
fn scene_overrides_name_and_hide_nodes() {
    let mut session = session(40, 6);
    submit(
        &mut session,
        json!({"kind": "column", "key": 1, "children": [
            {"kind": "drawing", "key": 2, "columns": 4, "rows": 1, "commands": [], "accessible": {"role": "img", "name": "Network map"}},
            {"kind": "rule", "key": 3, "accessible": {"hidden": true}},
            {"kind": "label", "key": 4, "text": "Status", "accessible": {"live": "assertive", "description": "Server status",
                "role_description": "status line", "value_text": "up", "labelled_by": 2, "described_by": 2, "controls": 5}},
            {"kind": "row", "key": 5, "accessible": {"name": "Tools"}, "children": [
                {"kind": "button", "key": 6, "text": "Go", "action": 1, "accessible": {"role": "none"}}]}]}),
    );
    let tree = tree(&mut session);
    let drawing = node(&tree, "2");
    assert_eq!(
        (drawing["role"].as_str(), drawing["name"].as_str()),
        (Some("img"), Some("Network map"))
    );
    assert!(!has_node(&tree, "3"));
    let status = node(&tree, "4");
    assert_eq!(status["live"], "assertive");
    assert_eq!(status["description"], "Server status");
    assert_eq!(status["role_description"], "status line");
    assert_eq!(status["value"]["text"], "up");
    assert_eq!(
        status["relations"],
        json!({"labelled_by": ["2"], "described_by": ["2"], "controls": ["5"]})
    );
    let group = node(&tree, "5");
    assert_eq!(
        (group["role"].as_str(), group["name"].as_str()),
        (Some("group"), Some("Tools"))
    );
    assert!(!has_node(&tree, "6"), "role none folds the node");
}

#[test]
fn invalid_overrides_are_rejected_and_keep_the_previous_scene() {
    let mut session = session(30, 4);
    submit(
        &mut session,
        json!({"kind": "label", "key": 1, "text": "kept"}),
    );
    for accessible in [
        json!({"role": "spinner"}),
        json!({"live": "loud"}),
        json!({"labelled_by": 99}),
    ] {
        let request = json!({"op": "submit", "root": {"kind": "label", "key": 1, "text": "new", "accessible": accessible}});
        let error = termite::document::execute(&mut session, &request.to_string()).unwrap_err();
        let message = root_cause(&error);
        assert!(
            message == "invalid widget configuration at component 1"
                || message == "component 99 is not mounted",
            "{message}"
        );
    }
    let unknown = json!({"op": "submit", "root": {"kind": "label", "key": 1, "text": "new", "accessible": {"alt": "x"}}});
    assert!(termite::document::execute(&mut session, &unknown.to_string()).is_err());
    assert_eq!(node(&tree(&mut session), "1")["name"], "kept");
}

#[test]
fn rust_overrides_and_custom_widgets_join_the_tree() {
    #[derive(Debug)]
    struct Dial(u8);
    impl CustomWidget for Dial {
        fn type_name(&self) -> &str {
            "dial"
        }
        fn render(&self, area: Rect, buffer: &mut Buffer, _: &RenderContext<'_>) {
            buffer.set_string(area.x, area.y, "(o)", CellStyle::new());
        }
        fn focusable(&self) -> bool {
            true
        }
        fn accessibility(&self) -> Accessibility {
            Accessibility::new(widget_api::Role::Meter)
                .label("Level")
                .value(self.0.to_string())
        }
    }
    let dial = WidgetHandle::new(Dial(4));
    let mut session = session(30, 4);
    session
        .submit(Node::column(
            1,
            vec![
                Node::custom_widget(2, &dial),
                Node::label(3, "★")
                    .with_accessible(Accessible::new().role(Role::Image).name("Favourite")),
                Node::label(4, "decoration").with_accessible(Accessible::new().hidden(true)),
                Node::button(5, "Go", 1).with_accessible(
                    Accessible::new()
                        .described_by(3)
                        .live(Live::Polite)
                        .role_description("action"),
                ),
            ],
        ))
        .unwrap();
    let tree = session.accessibility_tree().unwrap();
    let meter = tree.component(2).unwrap();
    assert_eq!(meter.role, Role::Meter);
    assert_eq!(meter.name.as_deref(), Some("Level"));
    assert_eq!(meter.value_text().as_deref(), Some("4"));
    assert!(meter.states.focusable);
    assert_eq!(tree.component(3).unwrap().role, Role::Image);
    assert_eq!(
        tree.component(3).unwrap().name.as_deref(),
        Some("Favourite")
    );
    assert!(tree.component(4).is_none());
    let button = tree.component(5).unwrap();
    assert_eq!(button.relations.described_by, ["3"]);
    assert_eq!(button.live, Live::Polite);
    assert_eq!(button.role_description.as_deref(), Some("action"));
    dial.update(|dial| dial.0 = 7);
    session
        .submit(Node::column(1, vec![Node::custom_widget(2, &dial)]))
        .unwrap();
    let tree = session.accessibility_tree().unwrap();
    assert_eq!(
        tree.component(2).unwrap().value_text().as_deref(),
        Some("7")
    );
    // A relationship to a component that is not mounted is an invalid view.
    let error = session
        .submit(Node::label(1, "x").with_accessible(Accessible::new().controls(42)))
        .unwrap_err();
    assert!(matches!(error, termite::Error::InvalidView(_)), "{error}");
    assert_eq!(error.to_string(), "invalid view");
    assert_eq!(root_cause(&error), "component 42 is not mounted");
}

#[test]
fn events_report_focus_name_value_and_state_changes() {
    let mut session = session(40, 6);
    submit(
        &mut session,
        json!({"kind": "column", "key": 1, "children": [
            {"kind": "button", "key": 2, "text": "One", "action": 1},
            {"kind": "button", "key": 3, "text": "Two", "action": 2},
            {"kind": "choice", "key": 4, "control": "checkbox", "items": [{"key": 1, "label": "Bold"}]},
            {"kind": "progress_bar", "key": 5, "progress": 0, "total": 100}]}),
    );
    assert_eq!(
        events(&mut session),
        json!({"events": [], "announcements": []})
    );
    press(&mut session, KeySymbol::Tab);
    assert_eq!(
        events(&mut session)["events"],
        json!([{"kind": "focus", "id": "3", "role": "button", "name": "Two"}])
    );
    assert_eq!(events(&mut session)["events"], json!([]));
    execute(
        &mut session,
        json!({"op": "update", "changes": [{"key": 3, "property": "text", "value": "Second"}]}),
    );
    assert_eq!(
        events(&mut session)["events"],
        json!([{"kind": "name", "id": "3", "from": "Two", "to": "Second"}])
    );
    press(&mut session, KeySymbol::Tab);
    press(&mut session, KeySymbol::Enter);
    let reply = events(&mut session);
    assert_eq!(reply["events"][0]["kind"], "focus");
    assert_eq!(
        reply["events"][1],
        json!({"kind": "state", "id": "4", "state": "checked", "value": true})
    );
    // Progress bars report each tenth of their range, not every value.
    let mut reported = Vec::new();
    for progress in [3, 7, 12, 15, 19, 21, 100] {
        submit(
            &mut session,
            json!({"kind": "column", "key": 1, "children": [
                {"kind": "button", "key": 2, "text": "One", "action": 1},
                {"kind": "button", "key": 3, "text": "Second", "action": 2},
                {"kind": "choice", "key": 4, "control": "checkbox", "items": [{"key": 1, "label": "Bold"}], "selected": [1]},
                {"kind": "progress_bar", "key": 5, "progress": progress, "total": 100}]}),
        );
        for event in events(&mut session)["events"].as_array().unwrap() {
            reported.push(event["to"].clone());
        }
    }
    assert_eq!(reported, [json!("12%"), json!("21%"), json!("100%")]);
}

#[test]
fn notifications_and_announcements_are_queued_with_history() {
    let mut session = session(60, 10);
    submit(
        &mut session,
        json!({"kind": "label", "key": 1, "text": "x"}),
    );
    events(&mut session);
    session
        .notify(
            Notification::new(RichText::plain("90% full"))
                .with_title("Disk")
                .with_severity(NotificationSeverity::Warning),
        )
        .unwrap();
    session
        .notify(
            Notification::new(RichText::plain("Lost connection"))
                .with_severity(NotificationSeverity::Error),
        )
        .unwrap();
    execute(&mut session, json!({"op": "announce", "text": "Saved"}));
    execute(
        &mut session,
        json!({"op": "announce", "text": "Stop", "politeness": "assertive"}),
    );
    let reply = events(&mut session);
    let texts: Vec<(String, String)> = reply["announcements"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| {
            (
                entry["text"].as_str().unwrap().into(),
                entry["politeness"].as_str().unwrap().into(),
            )
        })
        .collect();
    assert_eq!(
        texts,
        [
            ("Warning: Disk. 90% full".to_owned(), "polite".to_owned()),
            ("Error: Lost connection".to_owned(), "assertive".to_owned()),
            ("Saved".to_owned(), "polite".to_owned()),
            ("Stop".to_owned(), "assertive".to_owned()),
        ]
    );
    assert!(termite::document::execute(&mut session, r#"{"op":"announce","text":"  "}"#).is_err());
    for index in 0..60 {
        session
            .announce(format!("message {index}"), Politeness::Polite)
            .unwrap();
    }
    let history = session.announcements();
    assert_eq!(history.len(), termite::accessibility::ANNOUNCEMENT_HISTORY);
    assert_eq!(history.last().unwrap().text, "message 59");
    assert_eq!(history[0].text, "message 10");
}

#[test]
fn rapid_live_changes_are_coalesced() {
    let mut session = session(30, 4);
    submit(
        &mut session,
        json!({"kind": "label", "key": 1, "text": "0", "accessible": {"live": "polite"}}),
    );
    events(&mut session);
    let mut announcements = Vec::new();
    for step in 1..=10 {
        execute(
            &mut session,
            json!({"op": "update", "changes": [{"key": 1, "property": "text", "value": step.to_string()}]}),
        );
        session.draw().unwrap();
        execute(&mut session, json!({"op": "advance_clock", "millis": 100}));
        session.draw().unwrap();
    }
    while let Some(event) = session.poll_accessibility_event().unwrap() {
        if let AccessibilityEvent::Announcement(announcement) = event {
            announcements.push(announcement.text);
        }
    }
    assert!(announcements.len() <= 2, "{announcements:?}");
    assert_eq!(announcements.last().map(String::as_str), Some("10"));
}

#[test]
fn field_validation_failures_are_announced_and_mark_the_field_invalid() {
    let mut session = session(40, 4);
    submit(
        &mut session,
        json!({"kind": "editor", "key": 3, "mode": "field", "options": {"placeholder": "Code",
            "validators": [{"kind": "required"}], "validate_on": ["submitted"]}}),
    );
    events(&mut session);
    press(&mut session, KeySymbol::Enter);
    let reply = events(&mut session);
    assert_eq!(
        reply["announcements"],
        json!([{"text": "Code: a value is required", "politeness": "assertive", "time_ms": 0}])
    );
    assert_eq!(
        reply["events"],
        json!([{"kind": "state", "id": "3", "state": "invalid", "value": true}])
    );
    assert_eq!(node(&tree(&mut session), "3")["states"]["invalid"], true);
}

#[test]
fn the_linear_text_lists_landmarks_controls_and_focus() {
    let mut session = session(40, 8);
    execute(
        &mut session,
        json!({"op": "set_title", "title": "Settings"}),
    );
    submit(
        &mut session,
        json!({"kind": "column", "key": 1, "children": [
            {"kind": "header", "key": 2},
            {"kind": "choice", "key": 3, "control": "select", "prompt": "Theme", "items": [{"key": 1, "label": "dark"}], "selected": [1]},
            {"kind": "button", "key": 4, "text": "Save", "action": 1}]}),
    );
    let text = execute(&mut session, json!({"op": "accessibility_text"}))["text"].clone();
    assert_eq!(
        text,
        "Screen: Settings\nbanner: Settings\ncombobox Theme, dark, collapsed\nbutton Save\n\
         Focus: combobox Theme, dark, collapsed, 1 of 2 controls\n"
    );
    press(&mut session, KeySymbol::Tab);
    let text = session.accessibility_text(Some(20)).unwrap();
    assert!(
        text.ends_with("Focus: button Save,\n2 of 2 controls\n"),
        "{text}"
    );
}

#[test]
fn the_inspector_may_read_the_tree_and_the_text() {
    let mut session = session(20, 3);
    submit(
        &mut session,
        json!({"kind": "button", "key": 1, "text": "Go", "action": 1}),
    );
    session
        .start_devtools(termite::devtools::DevtoolsOptions::default().with_server(false))
        .unwrap();
    let tree = termite::document::execute(&mut session, r#"{"op":"accessibility_tree","root":1}"#)
        .unwrap();
    assert_eq!(tree["nodes"][0]["id"], "1");
    assert_eq!(tree["nodes"].as_array().unwrap().len(), 1);
}

/// Compare `actual` with a stored snapshot under `tests/snapshots/`, writing
/// it when `TERMITE_UPDATE_SNAPSHOTS` asks for that.
fn assert_text_snapshot(name: &str, actual: &str) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/snapshots")
        .join(name);
    let mode = termite::testing::UpdateMode::from_env();
    let stored = fs::read_to_string(&path).ok();
    if stored.as_deref() == Some(actual) {
        return;
    }
    let write = match mode {
        termite::testing::UpdateMode::Always => true,
        termite::testing::UpdateMode::New => stored.is_none(),
        _ => false,
    };
    if write {
        fs::write(&path, actual).unwrap();
        return;
    }
    panic!(
        "accessibility snapshot {name} differs; set TERMITE_UPDATE_SNAPSHOTS=1 to accept.\n--- stored\n{}\n--- actual\n{actual}",
        stored.unwrap_or_default()
    );
}

#[test]
fn the_gallery_matches_its_semantic_snapshots() {
    let mut session = session(120, 40);
    session.set_title("Termite Gallery").unwrap();
    session.submit(gallery::view()).unwrap();
    gallery::bind(&mut session).unwrap();
    let mut tree = String::new();
    let mut text = String::new();
    for pane in [10, 20, 30, 40, 50] {
        session.set_active_pane(2, Some(pane)).unwrap();
        let reply = execute(&mut session, json!({"op": "accessibility_tree"}));
        tree.push_str(&serde_json::to_string_pretty(&reply).unwrap());
        tree.push('\n');
        text.push_str(&session.accessibility_text(None).unwrap());
        text.push('\n');
    }
    assert_text_snapshot("accessibility-gallery.json", &tree);
    assert_text_snapshot("accessibility-gallery.txt", &text);
}

#[test]
fn an_absent_override_keeps_the_derived_text_and_an_empty_one_is_sent() {
    // D-28: absent or null means derived; an empty string replaces the
    // derived text with an empty one.
    let mut session = session(20, 4);
    submit(
        &mut session,
        json!({"kind": "column", "key": 1, "children": [
            {"kind": "button", "key": 2, "text": "Save", "action": 1,
             "accessible": {"description": "Writes the file"}},
            {"kind": "button", "key": 3, "text": "Save", "action": 1,
             "accessible": {"name": null}},
            {"kind": "button", "key": 4, "text": "Save", "action": 1,
             "accessible": {"name": "", "description": ""}}]}),
    );
    let tree = tree(&mut session);
    assert_eq!(node(&tree, "2")["name"], "Save");
    assert_eq!(node(&tree, "2")["description"], "Writes the file");
    assert_eq!(node(&tree, "3")["name"], "Save");
    assert_eq!(node(&tree, "4")["name"], "");
    assert_eq!(node(&tree, "4")["description"], "");
}

/// The innermost error of a chain: the specific message that `Display`
/// leaves to `source()`.
fn root_cause(error: &(dyn std::error::Error + 'static)) -> String {
    let mut cause = error;
    while let Some(next) = cause.source() {
        cause = next;
    }
    cause.to_string()
}
