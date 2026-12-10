//! Termite example apps that run inside a web page as a WebAssembly module.
//!
//! Each demo is a headless [`Session`] wrapped in a [`BrowserPage`], so the
//! browser transport's page painter (`crates/termite/src/browser/app.js`)
//! shows it exactly as it shows a session served by `BrowserHost`, but with
//! no server: the page hands each JSON packet to this module and paints the
//! JSON frame it returns. The app code is the repository's own examples,
//! compiled in unchanged.
//!
//! The WebAssembly interface is a handful of `extern "C"` functions with no
//! imports, so a few lines of JavaScript (`site/demo/termite-web.js`) load it
//! without generated bindings:
//!
//! 1. `termite_web_buffer(length)` returns a pointer to `length` writable bytes.
//! 2. Write a demo name there and call `termite_web_open(length, seconds, offset)`
//!    with the wall time in Unix seconds and its UTC offset; it returns a
//!    handle, or 0 for an unknown demo.
//! 3. Write a packet into a fresh buffer and call
//!    `termite_web_send(handle, length, now_ms)`. It returns the HTTP status the
//!    browser host would send; `termite_web_reply()` and
//!    `termite_web_reply_length()` locate the reply body.
//! 4. `termite_web_close(handle)` releases the session.

// The examples compiled in below carry their own unit tests, which compare
// frames with snapshot files under termite-tui's `tests/snapshots`. They run
// there; this crate's unit-test build is left empty so they do not look for
// (or write) snapshots here. `tests/demos.rs` drives the demos through the
// normal library build.
#![cfg(not(test))]
#![deny(missing_docs)]

use std::{cell::RefCell, io, time::Duration};

use termite::{
    Error, Event, RoutedInput, Session, Size, Theme, WallTime,
    browser::{BrowserPage, PageResponse},
};

#[allow(dead_code)]
#[path = "../../termite/examples/calculator.rs"]
mod calculator;
#[allow(dead_code)]
#[path = "../../termite/examples/counter.rs"]
mod counter;
#[allow(dead_code)]
#[path = "../../termite/examples/system_monitor.rs"]
mod system_monitor;
#[allow(dead_code)]
#[path = "../../termite/examples/tutorial_4.rs"]
mod todo;

/// The demos this module can open, by name.
pub const DEMOS: [&str; 4] = ["calculator", "counter", "monitor", "todo"];

enum App {
    Calculator(calculator::App),
    Counter(i64),
    Monitor(system_monitor::App),
    Todo(todo::App),
}

impl App {
    fn open(name: &str, session: &mut Session) -> Result<Option<Self>, Error> {
        Ok(Some(match name {
            "calculator" => {
                let app = calculator::App::default();
                app.mount(session)?;
                Self::Calculator(app)
            }
            "counter" => {
                session.submit(counter::view(0))?;
                Self::Counter(0)
            }
            "monitor" => {
                let app = system_monitor::App::new(session)?;
                app.mount(session)?;
                Self::Monitor(app)
            }
            "todo" => {
                session.set_stylesheet(todo::CSS)?;
                let app = todo::App::new();
                session.submit(todo::view(&app))?;
                session.focus(app.field)?;
                Self::Todo(app)
            }
            _ => return Ok(None),
        }))
    }

    /// Follow the session clock before a packet is answered. The page's
    /// heartbeat advances the clock, so the monitor samples while idle.
    fn tick(&mut self, session: &mut Session) -> Result<(), Error> {
        match self {
            Self::Monitor(app) => app.tick(session).map(drop),
            _ => Ok(()),
        }
    }

    /// Apply one routed input. A page cannot exit, so quitting is ignored.
    fn dispatch(&mut self, session: &mut Session, routed: &RoutedInput) -> Result<(), Error> {
        match self {
            Self::Calculator(app) => match routed.outcome {
                Event::Action(action) => app.act(session, action),
                _ => Ok(()),
            },
            Self::Counter(count) => counter::update(session, count, routed.outcome).map(drop),
            Self::Monitor(app) => match routed.outcome {
                Event::Action(action) => app.act(session, action).map(drop),
                _ => Ok(()),
            },
            Self::Todo(app) => todo::update(session, app, Some(routed.outcome)).map(drop),
        }
    }
}

/// One running demo: its app state and the browser page that paints it.
pub struct Demo {
    page: BrowserPage,
    app: App,
}

/// A reply to the page: the HTTP status the browser host would send and its body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    /// The HTTP status.
    pub status: u16,
    /// The response body.
    pub body: String,
}

impl Demo {
    /// Start the demo called `name` with its clock reading `wall_time`.
    /// Returns `Ok(None)` for a name outside [`DEMOS`].
    pub fn open(name: &str, wall_time: WallTime) -> io::Result<Option<Self>> {
        let mut session =
            Session::headless(Size::new(80, 24), Theme::default()).map_err(io::Error::other)?;
        session.set_wall_time(wall_time).map_err(io::Error::other)?;
        let Some(app) = App::open(name, &mut session).map_err(io::Error::other)? else {
            return Ok(None);
        };
        Ok(Some(Self {
            page: BrowserPage::new(session)?,
            app,
        }))
    }

    /// Answer one browser packet sent at the page's monotonic time `now`.
    pub fn handle(&mut self, packet: &[u8], now: Duration) -> Reply {
        if let Err(error) = self.app.tick(self.page.session_mut()) {
            return Reply {
                status: 500,
                body: error.to_string(),
            };
        }
        let app = &mut self.app;
        let response = self
            .page
            .handle(packet, now, |session, routed| app.dispatch(session, routed));
        match response {
            Ok(PageResponse::Frame(body)) => Reply { status: 200, body },
            Ok(PageResponse::Rejected { status, message }) => Reply {
                status,
                body: message.into(),
            },
            Ok(PageResponse::Closed(termite::browser::BrowserExit::ProtocolError)) => Reply {
                status: 400,
                body: "unsupported browser protocol version".into(),
            },
            Ok(PageResponse::Closed(_)) => Reply {
                status: 200,
                body: "null".into(),
            },
            Ok(_) => Reply {
                status: 500,
                body: "unsupported page response".into(),
            },
            Err(error) => Reply {
                status: 500,
                body: error.to_string(),
            },
        }
    }

    /// The session the demo runs in.
    pub fn session(&self) -> &Session {
        self.page.session()
    }

    /// Close the demo's session.
    pub fn close(self) -> Result<(), Error> {
        self.page.close()
    }
}

thread_local! {
    static DEMO_SLOTS: RefCell<Vec<Option<Demo>>> = const { RefCell::new(Vec::new()) };
    static INPUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static REPLY: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// Return a pointer to `length` bytes the host fills before the next call.
#[unsafe(no_mangle)]
pub extern "C" fn termite_web_buffer(length: usize) -> *mut u8 {
    INPUT.with_borrow_mut(|input| {
        input.clear();
        input.resize(length, 0);
        input.as_mut_ptr()
    })
}

fn take_input(length: usize) -> Vec<u8> {
    INPUT.with_borrow_mut(|input| {
        input.truncate(length);
        std::mem::take(input)
    })
}

/// Open the demo named by the first `length` buffer bytes. Returns its handle,
/// or 0 when the name is unknown or the wall time is out of range.
#[unsafe(no_mangle)]
pub extern "C" fn termite_web_open(length: usize, unix_seconds: f64, offset_seconds: i32) -> u32 {
    let name = take_input(length);
    let Ok(name) = std::str::from_utf8(&name) else {
        return 0;
    };
    let seconds = if unix_seconds.is_finite() {
        unix_seconds as i64
    } else {
        0
    };
    let wall_time = WallTime::new(seconds, offset_seconds)
        .or_else(|_| WallTime::new(seconds, 0))
        .unwrap_or(WallTime::EPOCH);
    let Ok(Some(demo)) = Demo::open(name, wall_time) else {
        return 0;
    };
    DEMO_SLOTS.with_borrow_mut(|slots| {
        slots.push(Some(demo));
        u32::try_from(slots.len()).unwrap_or(0)
    })
}

/// Answer the packet in the first `length` buffer bytes, sent at `now_ms`
/// milliseconds of page time. Returns the reply's HTTP status, or 0 for an
/// unknown handle.
#[unsafe(no_mangle)]
pub extern "C" fn termite_web_send(handle: u32, length: usize, now_ms: f64) -> u32 {
    let packet = take_input(length);
    let now = if now_ms.is_finite() && now_ms > 0.0 {
        Duration::from_secs_f64(now_ms / 1000.0)
    } else {
        Duration::ZERO
    };
    let reply = DEMO_SLOTS.with_borrow_mut(|slots| {
        let demo = slots.get_mut(slot(handle)?)?.as_mut()?;
        Some(demo.handle(&packet, now))
    });
    let Some(reply) = reply else {
        return 0;
    };
    REPLY.with_borrow_mut(|body| *body = reply.body.into_bytes());
    u32::from(reply.status)
}

/// The last reply body.
#[unsafe(no_mangle)]
pub extern "C" fn termite_web_reply() -> *const u8 {
    REPLY.with_borrow(|body| body.as_ptr())
}

/// The last reply body's length in bytes.
#[unsafe(no_mangle)]
pub extern "C" fn termite_web_reply_length() -> usize {
    REPLY.with_borrow(Vec::len)
}

/// Close a demo. Unknown handles are ignored.
#[unsafe(no_mangle)]
pub extern "C" fn termite_web_close(handle: u32) {
    let demo = DEMO_SLOTS.with_borrow_mut(|slots| slots.get_mut(slot(handle)?)?.take());
    if let Some(demo) = demo {
        let _ = demo.close();
    }
}

fn slot(handle: u32) -> Option<usize> {
    usize::try_from(handle).ok()?.checked_sub(1)
}
