use std::io::{self, BufRead, BufWriter, Write};

use termite::{Session, Size, Theme, document};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut session = match std::env::args().nth(1) {
        Some(options) => document::open(&options)?,
        None => Session::headless(Size::new(18, 6), Theme::default())?,
    };
    let mut output = BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let response = document::execute(&mut session, &line?)?;
        writeln!(output, "{response}")?;
    }
    output.flush()?;
    session.close()?;
    Ok(())
}
