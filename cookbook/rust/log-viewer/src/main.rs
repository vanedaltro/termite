//! Follow a log file in the terminal.
//!
//! ```sh
//! cargo run -- /var/log/app.log    # follow a file
//! cargo run -- --demo              # follow a generated sample log
//! ```

use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;
use std::time::Duration;

use log_viewer::{App, run};
use termite::Theme;
use termite::immediate::ImmediateTerminal;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = match std::env::args_os().nth(1) {
        Some(argument) if argument == "--demo" => start_demo_writer()?,
        Some(argument) => PathBuf::from(argument),
        None => {
            eprintln!("usage: log-viewer FILE | --demo");
            std::process::exit(2);
        }
    };
    let mut app = App::new(path);
    let mut terminal = ImmediateTerminal::live(Theme::default())?;
    let result = run(&mut terminal, &mut app);
    // Restore the terminal before reporting an error.
    terminal.close()?;
    Ok(result?)
}

/// Write a sample log to a temporary file and keep appending to it from a
/// background thread, so `--demo` has something to follow.
fn start_demo_writer() -> std::io::Result<PathBuf> {
    let path = std::env::temp_dir().join(format!("log-viewer-demo-{}.log", std::process::id()));
    let mut file = OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .open(&path)?;
    std::thread::spawn(move || {
        let messages = [
            "INFO  http: GET /api/orders 200 12ms",
            "DEBUG cache: hit ratio 0.93",
            "INFO  http: POST /api/orders 201 48ms",
            "WARN  db: slow query took 812ms",
            "ERROR payments: upstream timeout after 5000ms",
            "    retrying in 2s (attempt 1 of 3)",
            "TRACE scheduler: tick",
        ];
        for line in 0.. {
            let message = messages[line % messages.len()];
            if writeln!(file, "#{line:05} {message}").is_err() {
                break;
            }
            // Pace the generator so the log grows at a readable speed.
            std::thread::sleep(Duration::from_millis(400)); // allow-sleep: paces the demo log
        }
    });
    Ok(path)
}
