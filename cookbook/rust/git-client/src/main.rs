//! Browse a git repository's status, history and diffs. Read-only.
//!
//! ```sh
//! cargo run                  # the repository in the current directory
//! cargo run -- ~/src/project # another repository
//! ```

use git_client::{App, Repo, run};
use termite::Theme;
use termite::immediate::ImmediateTerminal;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = std::env::args_os().nth(1).unwrap_or_else(|| ".".into());
    let repo = Repo::new(dir);
    // Fail early, before taking over the terminal, outside a repository.
    repo.git(&["rev-parse", "--git-dir"])?;
    let mut app = App::new(repo);
    let mut terminal = ImmediateTerminal::live(Theme::default())?;
    let result = run(&mut terminal, &mut app);
    terminal.close()?;
    Ok(result?)
}
