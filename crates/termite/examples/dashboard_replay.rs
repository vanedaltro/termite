use std::io::{self, BufWriter};

use termite::{Session, Size, Theme, document};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut session = match std::env::args().nth(1) {
        Some(options) => document::open(&options)?,
        None => Session::headless(Size::new(18, 6), Theme::default())?,
    };
    document::replay(
        &mut session,
        io::stdin().lock(),
        BufWriter::new(io::stdout().lock()),
    )?;
    session.close()?;
    Ok(())
}
