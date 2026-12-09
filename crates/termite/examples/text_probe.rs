//! Measure how this terminal draws the clusters Termite's width profiles
//! cover, and show the fallback row Termite would use without the probe.
//!
//! ```text
//! cargo run -p termite-tui --example text_probe            # a table
//! cargo run -p termite-tui --example text_probe -- --json  # the text_width_state reply
//! cargo run -p termite-tui --example text_probe -- --timeout 500
//! ```
//!
//! The probe needs the Crossterm backend on a Unix terminal. It writes each
//! class's probe cluster on the first row, asks for the cursor position and
//! reads every reply with one deadline, then draws one frame of samples
//! (with cursor re-synchronisation and a hyperlink) and restores the terminal.
//! Run it in each terminal of the support matrix to fill the fallback table.

use std::time::Duration;

use termite::{
    Backend, InputModes, Node, RichText, Session, SessionOptions, TextSpan, TextTarget, TextWidth,
    Theme, Viewport, document,
    text::{self, ClusterClass, TerminalIdentity, WidthProfile},
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut json = false;
    let mut timeout = termite::DEFAULT_PROBE_TIMEOUT;
    let mut arguments = std::env::args().skip(1);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--json" => json = true,
            "--timeout" => {
                let millis: u64 = arguments
                    .next()
                    .and_then(|value| value.parse().ok())
                    .filter(|millis| (1..=5000).contains(millis))
                    .ok_or("--timeout takes 1 to 5000 milliseconds")?;
                timeout = Duration::from_millis(millis);
            }
            _ => return Err(format!("unknown argument {argument:?}").into()),
        }
    }

    let mut session = Session::open(
        SessionOptions {
            backend: Backend::Crossterm,
            viewport: Viewport::Fullscreen,
            input: InputModes::default(),
            scrolling_regions: false,
        },
        Theme::default(),
    )?;
    let state = session.set_text_width(TextWidth {
        probe_timeout: timeout,
        ..TextWidth::probe()
    })?;
    let reply = document::execute(&mut session, r#"{"op":"text_width_state"}"#)?;
    session.set_hyperlinks(true)?;
    session.submit(samples())?;
    session.draw()?;
    session.close()?;

    if json {
        println!("{reply}");
        return Ok(());
    }
    let terminal = state.terminal.clone().unwrap_or_default();
    let identity = TerminalIdentity {
        term_program: terminal.term_program.as_deref(),
        term: terminal.term.as_deref(),
        vte: terminal.vte,
        windows_terminal: terminal.windows_terminal,
        xtversion: terminal.xtversion.as_deref(),
    };
    let row = text::fallback_row(&identity);
    println!(
        "terminal: TERM_PROGRAM={} TERM={} VTE={} WT_SESSION={} XTVERSION={}",
        terminal.term_program.as_deref().unwrap_or("-"),
        terminal.term.as_deref().unwrap_or("-"),
        terminal.vte,
        terminal.windows_terminal,
        terminal.xtversion.as_deref().unwrap_or("-"),
    );
    let probe = state.probe.clone().unwrap_or_default();
    if let Some(reason) = &probe.skipped {
        println!("probe: not run ({reason})");
    } else {
        println!(
            "probe: mode 2027 {} -> {}{}",
            probe.mode_2027_before.name(),
            probe.mode_2027.name(),
            if probe.timed_out { ", timed out" } else { "" }
        );
    }
    println!("fallback row: {}", row.name);
    println!();
    println!("| Class | Cluster | Measured | Fallback | Default |");
    println!("| --- | --- | --- | --- | --- |");
    for class in ClusterClass::UNCERTAIN {
        let cluster = class.probe_cluster();
        let measured = probe
            .widths
            .iter()
            .find(|(measured, _)| *measured == class)
            .map_or("-".to_owned(), |(_, width)| width.to_string());
        println!(
            "| `{class}` | {cluster} | {measured} | {} | {} |",
            text::cluster_width(cluster, &row.profile),
            text::cluster_width(cluster, &WidthProfile::DEFAULT),
        );
    }
    Ok(())
}

/// One row per class: the probe cluster between bars, so a misaligned bar
/// shows a width the terminal disagrees with.
fn samples() -> Node {
    let rows = ClusterClass::UNCERTAIN
        .into_iter()
        .enumerate()
        .map(|(index, class)| {
            Node::label(
                10 + index as u64,
                format!("|{}| {class}", class.probe_cluster()),
            )
        })
        .chain([Node::rich_text(
            9,
            RichText::new(vec![
                TextSpan::plain("link \u{2764}\u{fe0f}")
                    .targeted(TextTarget::Link("https://example.com/termite".into())),
            ]),
        )])
        .collect();
    Node::column(1, rows)
}
