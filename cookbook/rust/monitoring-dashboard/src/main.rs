//! Watch simulated services.
//!
//! ```sh
//! cargo run
//! ```

use monitoring_dashboard::{App, Simulated, run};
use termite::Theme;
use termite::immediate::ImmediateTerminal;

fn main() -> Result<(), termite::Error> {
    // Swap `Simulated` for your own `Source` to show real measurements.
    let mut app = App::new(Box::new(Simulated));
    let mut terminal = ImmediateTerminal::live(Theme::default())?;
    let result = run(&mut terminal, &mut app);
    terminal.close()?;
    result
}
