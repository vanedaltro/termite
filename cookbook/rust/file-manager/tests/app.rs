//! Drive the file manager headless with scripted input over a scratch
//! directory and compare the screen with the snapshots in `tests/snapshots`.
//!
//! A missing snapshot is written on the first local run; review and commit
//! it. `TERMITE_UPDATE_SNAPSHOTS=1 cargo test` accepts changed ones. With
//! `CI` set, a missing or different snapshot fails.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use file_manager::{App, Dialog, Flow};
use termite::immediate::ImmediateTerminal;
use termite::{InteractionInput, KeyPhase, KeySymbol, Modifiers, Size, Theme, assert_snapshot};

/// A fresh directory tree for one test:
///
/// ```text
/// docs/guide.md  docs/todo.txt  src/main.rs  data.bin  notes.txt  .env
/// ```
fn tree(name: &str) -> PathBuf {
    let root = std::env::temp_dir()
        .join(format!("file-manager-tests-{}", std::process::id()))
        .join(name);
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("docs")).unwrap();
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(root.join("docs/guide.md"), "# Guide\n\nStart here.\n").unwrap();
    fs::write(root.join("docs/todo.txt"), "- write tests\n").unwrap();
    fs::write(
        root.join("src/main.rs"),
        "fn main() {\n\tprintln!(\"hello\");\n}\n",
    )
    .unwrap();
    fs::write(root.join("data.bin"), [0u8, 159, 146, 150, 0, 1, 2, 3]).unwrap();
    fs::write(
        root.join("notes.txt"),
        "Buy milk.\nCall Ada about the engine.\n",
    )
    .unwrap();
    fs::write(root.join(".env"), "SECRET=1\n").unwrap();
    root
}

fn start(root: &Path) -> (ImmediateTerminal, App) {
    let terminal = ImmediateTerminal::headless(Size::new(70, 18), Theme::default()).unwrap();
    let app = App::new(root.to_path_buf(), root.join("docs")).unwrap();
    (terminal, app)
}

fn key(key: KeySymbol) -> InteractionInput {
    InteractionInput::Key {
        key,
        phase: KeyPhase::Press,
        modifiers: Modifiers::default(),
    }
}

/// Queue keys as the terminal would report them, run every queued event
/// through the app as the event loop does, then draw.
// `next_event` is `poll_event` from termite-tui 0.6; the starter still builds on 0.5.
#[allow(deprecated)]
fn send(
    terminal: &mut ImmediateTerminal,
    app: &mut App,
    keys: impl IntoIterator<Item = KeySymbol>,
) {
    for symbol in keys {
        terminal.inject(key(symbol)).unwrap();
    }
    while let Some(event) = terminal.next_event(Duration::ZERO).unwrap() {
        assert_eq!(app.update(Some(event)), Flow::Continue);
    }
    terminal.draw(|frame| app.draw(frame)).unwrap();
}

fn selected(app: &App) -> String {
    app.panes[app.active].selected().unwrap().name.clone()
}

#[test]
fn lists_directories_first_and_previews_the_selection() {
    let root = tree("listing");
    let (mut terminal, mut app) = start(&root);
    // docs/, src/, data.bin, notes.txt: select notes.txt.
    send(&mut terminal, &mut app, [KeySymbol::End]);
    assert_eq!(selected(&app), "notes.txt");
    assert_snapshot!(terminal, "file_manager_listing");
    send(&mut terminal, &mut app, [KeySymbol::Up]);
    assert_snapshot!(terminal, "file_manager_binary_preview");
}

#[test]
fn enter_opens_a_directory_and_backspace_returns_to_it() {
    let root = tree("navigate");
    let (mut terminal, mut app) = start(&root);
    send(&mut terminal, &mut app, [KeySymbol::Down, KeySymbol::Enter]);
    assert_eq!(app.panes[0].dir, root.join("src"));
    assert_snapshot!(terminal, "file_manager_inside_src");
    send(&mut terminal, &mut app, [KeySymbol::Backspace]);
    assert_eq!(app.panes[0].dir, root);
    assert_eq!(selected(&app), "src", "the directory we left is selected");
}

#[test]
fn hidden_files_toggle() {
    let root = tree("hidden");
    let (mut terminal, mut app) = start(&root);
    assert!(
        app.panes[0]
            .entries
            .iter()
            .all(|entry| entry.name != ".env")
    );
    send(&mut terminal, &mut app, [KeySymbol::Character('.')]);
    assert!(
        app.panes[0]
            .entries
            .iter()
            .any(|entry| entry.name == ".env")
    );
}

#[test]
fn copying_over_a_file_asks_first() {
    let root = tree("copy");
    let (mut terminal, mut app) = start(&root);
    // notes.txt is not in docs/: copied straight away.
    send(
        &mut terminal,
        &mut app,
        [KeySymbol::End, KeySymbol::Character('c')],
    );
    assert_eq!(app.status, "copied notes.txt");
    assert!(root.join("docs/notes.txt").is_file());

    // Change the copy, then copy again: that would replace it, so ask.
    fs::write(root.join("docs/notes.txt"), "edited\n").unwrap();
    send(&mut terminal, &mut app, [KeySymbol::Character('c')]);
    assert!(matches!(app.dialog, Some(Dialog::Confirm(_))));
    assert_snapshot!(terminal, "file_manager_confirm_replace");
    // Enter is not "yes": the file is kept.
    send(&mut terminal, &mut app, [KeySymbol::Enter]);
    assert_eq!(app.dialog, None);
    assert_eq!(
        fs::read_to_string(root.join("docs/notes.txt")).unwrap(),
        "edited\n"
    );
    // `y` confirms.
    send(
        &mut terminal,
        &mut app,
        [KeySymbol::Character('c'), KeySymbol::Character('y')],
    );
    assert_eq!(
        fs::read_to_string(root.join("docs/notes.txt")).unwrap(),
        "Buy milk.\nCall Ada about the engine.\n"
    );
}

#[test]
fn deleting_needs_a_confirmation() {
    let root = tree("delete");
    let (mut terminal, mut app) = start(&root);
    send(
        &mut terminal,
        &mut app,
        [KeySymbol::End, KeySymbol::Character('d')],
    );
    assert_snapshot!(terminal, "file_manager_confirm_delete");
    send(&mut terminal, &mut app, [KeySymbol::Character('n')]);
    assert!(
        root.join("notes.txt").exists(),
        "any key but y keeps the file"
    );
    assert_eq!(app.status, "cancelled");

    send(
        &mut terminal,
        &mut app,
        [KeySymbol::Character('d'), KeySymbol::Character('y')],
    );
    assert!(!root.join("notes.txt").exists());
    assert_eq!(app.status, "deleted notes.txt");

    // A directory that is not empty is never removed.
    send(
        &mut terminal,
        &mut app,
        [
            KeySymbol::Home,
            KeySymbol::Character('d'),
            KeySymbol::Character('y'),
        ],
    );
    assert!(root.join("docs/guide.md").exists());
    assert!(app.status.starts_with("failed"), "{}", app.status);
}

#[test]
fn new_directories_are_created_in_the_active_pane() {
    let root = tree("mkdir");
    let (mut terminal, mut app) = start(&root);
    send(
        &mut terminal,
        &mut app,
        [KeySymbol::Tab, KeySymbol::Character('n')],
    );
    send(
        &mut terminal,
        &mut app,
        "drafts".chars().map(KeySymbol::Character),
    );
    assert_snapshot!(terminal, "file_manager_new_directory");
    send(&mut terminal, &mut app, [KeySymbol::Enter]);
    assert!(root.join("docs/drafts").is_dir());
    assert_eq!(selected(&app), "drafts");
    // Names that would leave the directory are refused.
    send(&mut terminal, &mut app, [KeySymbol::Character('n')]);
    send(
        &mut terminal,
        &mut app,
        "../x".chars().map(KeySymbol::Character),
    );
    send(&mut terminal, &mut app, [KeySymbol::Enter]);
    assert!(!root.join("x").exists());
}
