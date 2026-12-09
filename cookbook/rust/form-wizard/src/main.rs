//! Run the sign-up wizard, then print what was entered.
//!
//! ```sh
//! cargo run
//! ```

use form_wizard::{App, run};
use termite::Theme;
use termite::immediate::ImmediateTerminal;

fn main() -> Result<(), termite::Error> {
    let mut app = App::new();
    let mut terminal = ImmediateTerminal::live(Theme::default())?;
    let result = run(&mut terminal, &mut app);
    terminal.close()?;
    result?;
    if app.submitted {
        // A real app would send this to a server; the starter prints it.
        for field in app.steps.iter().flat_map(|step| &step.fields) {
            println!("{}: {}", field.label, field.input.display());
        }
    } else {
        println!("cancelled");
    }
    Ok(())
}
