//! Chat with a local echo server.
//!
//! ```sh
//! cargo run                              # start a loopback echo server and join it
//! cargo run -- --nick ada                # choose a name
//! cargo run -- --connect 127.0.0.1:4000  # join a server speaking the same protocol
//! ```

use std::net::SocketAddr;

use chat_client::{App, TcpTransport, echo_server, run};
use termite::Theme;
use termite::immediate::ImmediateTerminal;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut nick = String::from("you");
    let mut address: Option<SocketAddr> = None;
    let mut arguments = std::env::args().skip(1);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--nick" => nick = arguments.next().ok_or("--nick needs a name")?,
            "--connect" => {
                address = Some(
                    arguments
                        .next()
                        .ok_or("--connect needs an address")?
                        .parse()?,
                )
            }
            other => return Err(format!("unknown argument {other}").into()),
        }
    }
    // Without --connect, run the echo server in this process on 127.0.0.1.
    let address = match address {
        Some(address) => address,
        None => echo_server()?,
    };
    let mut terminal = ImmediateTerminal::live(Theme::default())?;
    let transport = TcpTransport::connect(address, terminal.waker());
    let result = match transport {
        Ok(transport) => {
            let mut app = App::new(Box::new(transport), &nick);
            run(&mut terminal, &mut app).map_err(Into::into)
        }
        Err(error) => Err(error.into()),
    };
    terminal.close()?;
    result
}
