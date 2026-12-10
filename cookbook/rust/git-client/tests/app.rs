//! Drive the git client headless with scripted input over a scratch
//! repository and compare the screen with the snapshots in
//! `tests/snapshots`.
//!
//! The repository is built with fixed names, email addresses and dates and
//! with the user's git configuration ignored, so its commit hashes, and the
//! frames, are the same on every machine.
//!
//! A missing snapshot is written on the first local run; review and commit
//! it. `TERMITE_UPDATE_SNAPSHOTS=1 cargo test` accepts changed ones. With
//! `CI` set, a missing or different snapshot fails.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use git_client::{App, Flow, Repo, View};
use termite::immediate::ImmediateTerminal;
use termite::{InteractionInput, KeyPhase, KeySymbol, Modifiers, Size, Theme, assert_snapshot};

/// Environment that keeps git away from the user's and the system's
/// configuration and fixes every name and date.
fn isolated(root: &Path) -> Vec<(OsString, OsString)> {
    let empty = root.join("empty.gitconfig");
    fs::write(&empty, "").unwrap();
    [
        ("GIT_CONFIG_GLOBAL", empty.into_os_string()),
        ("GIT_CONFIG_NOSYSTEM", "1".into()),
        ("LC_ALL", "C".into()),
        ("GIT_AUTHOR_NAME", "Ada Lovelace".into()),
        ("GIT_AUTHOR_EMAIL", "ada@example.com".into()),
        ("GIT_AUTHOR_DATE", "2026-03-01T12:00:00+00:00".into()),
        ("GIT_COMMITTER_NAME", "Ada Lovelace".into()),
        ("GIT_COMMITTER_EMAIL", "ada@example.com".into()),
        ("GIT_COMMITTER_DATE", "2026-03-01T12:00:00+00:00".into()),
    ]
    .into_iter()
    .map(|(key, value)| (OsString::from(key), value))
    .collect()
}

fn git(dir: &Path, env: &[(OsString, OsString)], args: &[&str]) {
    let status = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .envs(env.iter().map(|(k, v)| (k, v)))
        .output()
        .unwrap();
    assert!(
        status.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&status.stderr)
    );
}

/// A repository with three commits and some uncommitted work:
/// a modified README.md, a staged notes.txt and an untracked todo.txt.
fn repository(name: &str) -> (PathBuf, Vec<(OsString, OsString)>) {
    let root = std::env::temp_dir()
        .join(format!("git-client-tests-{}", std::process::id()))
        .join(name);
    let _ = fs::remove_dir_all(&root);
    let dir = root.join("demo");
    fs::create_dir_all(dir.join("src")).unwrap();
    let env = isolated(&root);
    let run = |args: &[&str]| git(&dir, &env, args);
    run(&["init", "--quiet", "--initial-branch=main"]);
    run(&["config", "core.autocrlf", "false"]);
    run(&["config", "commit.gpgsign", "false"]);
    fs::write(dir.join("README.md"), "# Demo\n\nA small library.\n").unwrap();
    fs::write(
        dir.join("src/lib.rs"),
        "pub fn add(a: i32, b: i32) -> i32 {\n    a + b\n}\n",
    )
    .unwrap();
    run(&["add", "."]);
    run(&["commit", "--quiet", "-m", "Initial commit"]);
    fs::write(
        dir.join("src/lib.rs"),
        "pub fn add(a: i32, b: i32) -> i32 {\n    a + b\n}\n\npub fn sub(a: i32, b: i32) -> i32 {\n    a - b\n}\n",
    )
    .unwrap();
    run(&["commit", "--quiet", "-am", "Add subtraction"]);
    fs::write(dir.join("CHANGELOG.md"), "# Changelog\n\n- Added `sub`.\n").unwrap();
    run(&["add", "CHANGELOG.md"]);
    run(&["commit", "--quiet", "-m", "Start a changelog"]);
    fs::write(
        dir.join("README.md"),
        "# Demo\n\nA small arithmetic library.\n",
    )
    .unwrap();
    fs::write(dir.join("notes.txt"), "Release on Friday.\n").unwrap();
    run(&["add", "notes.txt"]);
    fs::write(dir.join("todo.txt"), "- multiply\n- divide\n").unwrap();
    (dir, env)
}

fn start(name: &str) -> (ImmediateTerminal, App, PathBuf) {
    let (dir, env) = repository(name);
    let terminal = ImmediateTerminal::headless(Size::new(100, 20), Theme::default()).unwrap();
    let mut repo = Repo::new(&dir);
    repo.env = env;
    (terminal, App::new(repo), dir)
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

#[test]
fn status_lists_changes_and_shows_the_working_tree_diff() {
    let (mut terminal, mut app, _dir) = start("status");
    send(&mut terminal, &mut app, []);
    assert_eq!(app.branch.name, "main");
    let paths: Vec<_> = app.files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(paths, ["README.md", "notes.txt", "todo.txt"]);
    assert_snapshot!(terminal, "git_client_status");
}

#[test]
fn staged_and_untracked_files_have_their_own_diffs() {
    let (mut terminal, mut app, _dir) = start("staged");
    send(&mut terminal, &mut app, [KeySymbol::Down]);
    assert!(
        app.diff.iter().any(|line| line == "+Release on Friday."),
        "the staged diff"
    );
    send(&mut terminal, &mut app, [KeySymbol::Down]);
    assert_eq!(app.diff[0], "untracked: todo.txt");
    assert_snapshot!(terminal, "git_client_untracked");
}

#[test]
fn the_log_shows_commits_and_their_patches() {
    let (mut terminal, mut app, _dir) = start("log");
    send(&mut terminal, &mut app, [KeySymbol::Tab, KeySymbol::Down]);
    assert_eq!(app.view, View::Log);
    let subjects: Vec<_> = app.commits.iter().map(|c| c.subject.as_str()).collect();
    assert_eq!(
        subjects,
        ["Start a changelog", "Add subtraction", "Initial commit"]
    );
    assert_snapshot!(terminal, "git_client_log");
    // Page through a long patch.
    send(&mut terminal, &mut app, [KeySymbol::PageDown]);
    assert!(app.diff_scroll > 0);
}

#[test]
fn nothing_is_written_to_the_repository() {
    let (mut terminal, mut app, dir) = start("read-only");
    let index = fs::read(dir.join(".git/index")).unwrap();
    send(
        &mut terminal,
        &mut app,
        [
            KeySymbol::Down,
            KeySymbol::Down,
            KeySymbol::Tab,
            KeySymbol::Down,
            KeySymbol::Character('r'),
        ],
    );
    assert_eq!(
        fs::read(dir.join(".git/index")).unwrap(),
        index,
        "the index is untouched"
    );
    assert!(!dir.join(".git/index.lock").exists());
}

#[test]
fn errors_show_in_the_footer() {
    let root = std::env::temp_dir().join(format!("git-client-tests-{}", std::process::id()));
    let outside = root.join("not-a-repository");
    fs::create_dir_all(&outside).unwrap();
    let mut repo = Repo::new(&outside);
    repo.env = isolated(&root);
    // GIT_CEILING_DIRECTORIES keeps git from finding a repository above.
    repo.env
        .push(("GIT_CEILING_DIRECTORIES".into(), root.into_os_string()));
    let mut app = App::new(repo);
    let mut terminal = ImmediateTerminal::headless(Size::new(100, 20), Theme::default()).unwrap();
    send(&mut terminal, &mut app, []);
    assert!(
        app.error
            .as_deref()
            .unwrap_or_default()
            .contains("not a git repository")
    );
}
