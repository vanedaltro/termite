//! Browse files in two panes.
//!
//! ```sh
//! cargo run                 # both panes in the current directory
//! cargo run -- ~/src /tmp   # choose the left and right directories
//! ```

use std::path::PathBuf;

use file_manager::{App, run};
use termite::Theme;
use termite::immediate::ImmediateTerminal;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut arguments = std::env::args_os().skip(1).map(PathBuf::from);
    let left = match arguments.next() {
        Some(dir) => dir,
        None => std::env::current_dir()?,
    };
    let right = arguments.next().unwrap_or_else(|| left.clone());
    // Absolute paths make "go to parent" work from a relative argument.
    let mut app = App::new(left.canonicalize()?, right.canonicalize()?)?;
    let mut terminal = ImmediateTerminal::live(Theme::default())?;
    let result = run(&mut terminal, &mut app);
    terminal.close()?;
    Ok(result?)
}
