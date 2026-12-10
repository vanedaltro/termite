//! Termite's C ABI, which the C, C++, Python, Go and Lua bindings load.
//!
//! Every function is `extern "C"`, and most return a status code; pointer
//! contracts, layouts and the ABI version history are documented in
//! `include/termite.h`. The ABI version is
//! [`termite_abi_version`]: the major version in the high 16 bits and the
//! minor version in the low 16 bits.
//!
//! A session is a handle that belongs to the thread that opened it. The flat
//! [`TermiteNode`] array of `termite_submit` describes a basic view, and the
//! JSON dashboard protocol (`termite_runtime`, see
//! `docs/dashboard-protocol.md`) reaches the rest of the runtime.
#![deny(missing_docs)]
mod wire;

use std::{
    any::Any,
    borrow::Cow,
    cell::RefCell,
    collections::HashMap,
    panic::{AssertUnwindSafe, catch_unwind},
    ptr, slice, str,
    sync::{
        LazyLock, Mutex, MutexGuard,
        atomic::{AtomicU64, Ordering},
    },
    thread::{self, ThreadId},
    time::Duration,
};

use termite::{Error, RenderedFrame, Session, Size, Theme, document::DocumentError};
pub use wire::{TermiteEvent, TermiteNode, TermiteStyle};

type Handle = u64;
type Status = i32;
type Fallible<T> = Result<T, Status>;
/// The result of an exported call: a status with the detail that
/// `termite_last_error` reports.
type Outcome<T = ()> = Result<T, Failure>;

const INVALID_ARGUMENT: Status = 1;
const INVALID_HANDLE: Status = 2;
const WRONG_THREAD: Status = 3;
const BUFFER_TOO_SMALL: Status = 4;
const INVALID_VIEW: Status = 5;
const TERMINAL_ERROR: Status = 6;
const PANIC: Status = 7;
const CLOSED: Status = 8;
const INVALID_UTF8: Status = 9;
const UNSUPPORTED: Status = 10;
const QUEUE_FULL: Status = 11;
const MAX_DOCUMENT_BYTES: usize = 1_048_576;

static NEXT_HANDLE: AtomicU64 = AtomicU64::new(1);
static OWNERS: LazyLock<Mutex<HashMap<Handle, ThreadId>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
/// Cross-thread wakers by waker id, which is the session handle. Any thread
/// may look one up; closing the session removes it.
static WAKERS: LazyLock<Mutex<HashMap<Handle, termite::Waker>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

/// `termite_event_loop_features` bits.
const LOOP_WAKE: u64 = 1;
const LOOP_POST: u64 = 1 << 1;
const LOOP_WAIT_FD: u64 = 1 << 2;
const LOOP_WAIT_HANDLE: u64 = 1 << 3;
const LOOP_NEXT_DEADLINE: u64 = 1 << 4;

thread_local! {
    static SESSIONS: RefCell<Registry> = RefCell::new(Registry(HashMap::new()));
    /// The detail of this thread's last failed open or close, which
    /// `termite_last_error` reports for handle 0; empty after a success.
    static THREAD_ERROR: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

struct Entry {
    session: Session,
    snapshot: Vec<u8>,
    drawn_frame: Option<RenderedFrame>,
    attributed_snapshot: Option<Vec<u8>>,
    runtime_reply: Vec<u8>,
    /// The detail of the last failed call on the session; empty after a
    /// success.
    last_error: Vec<u8>,
    close_only: bool,
}

/// Why a call failed: the status it returns, a frozen kind, the document
/// operation when one failed, and a message whose text is not frozen.
#[derive(Debug)]
struct Failure {
    status: Status,
    kind: &'static str,
    op: Option<String>,
    message: Cow<'static, str>,
}

impl Failure {
    fn new(status: Status, kind: &'static str, message: impl Into<Cow<'static, str>>) -> Self {
        Self {
            status,
            kind,
            op: None,
            message: message.into(),
        }
    }

    fn panic(payload: &(dyn Any + Send)) -> Self {
        let text = payload
            .downcast_ref::<&str>()
            .map(|text| (*text).to_owned())
            .or_else(|| payload.downcast_ref::<String>().cloned());
        let message = match text {
            Some(text) => format!("the runtime panicked: {text}"),
            None => "the runtime panicked".to_owned(),
        };
        Self::new(PANIC, "panic", message)
    }

    /// The `termite_last_error` object of a failure in the C function `op`.
    fn encode(&self, op: &str) -> Vec<u8> {
        serde_json::json!({
            "status": self.status,
            "kind": self.kind,
            "op": self.op.as_deref().unwrap_or(op),
            "message": self.message,
        })
        .to_string()
        .into_bytes()
    }
}

impl From<Status> for Failure {
    /// A failure with no more to say than its status.
    fn from(status: Status) -> Self {
        let (kind, message) = match status {
            INVALID_ARGUMENT => ("invalid_argument", "invalid argument"),
            INVALID_HANDLE => ("invalid_handle", "no open session has this handle"),
            WRONG_THREAD => ("wrong_thread", "the session belongs to another thread"),
            BUFFER_TOO_SMALL => ("buffer_too_small", "the output buffer is too small"),
            INVALID_VIEW => ("invalid_view", "invalid node tree or style"),
            TERMINAL_ERROR => ("terminal_error", "terminal error"),
            PANIC => ("panic", "the runtime panicked"),
            CLOSED => ("closed", "the session is closed"),
            INVALID_UTF8 => ("invalid_utf8", "the text is not UTF-8"),
            UNSUPPORTED => ("unsupported", "unsupported"),
            QUEUE_FULL => ("queue_full", "the message queue is full"),
            _ => ("unknown", "failed"),
        };
        Self::new(status, kind, message)
    }
}

struct Registry(HashMap<Handle, Entry>);

impl Drop for Registry {
    fn drop(&mut self) {
        let mut owners = owners();
        let mut wakers = wakers();
        for handle in self.0.keys() {
            owners.remove(handle);
            wakers.remove(handle);
        }
    }
}

fn wakers() -> MutexGuard<'static, HashMap<Handle, termite::Waker>> {
    WAKERS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn lookup_waker(id: Handle) -> Fallible<termite::Waker> {
    wakers().get(&id).cloned().ok_or(INVALID_HANDLE)
}

fn owners() -> MutexGuard<'static, HashMap<Handle, ThreadId>> {
    OWNERS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn owner_check(handle: Handle) -> Fallible<()> {
    match owners().get(&handle) {
        None => Err(INVALID_HANDLE),
        Some(owner) if *owner != thread::current().id() => Err(WRONG_THREAD),
        Some(_) => Ok(()),
    }
}

fn with_entry(handle: Handle, run: impl FnOnce(&mut Entry) -> Outcome) -> Outcome {
    owner_check(handle)?;
    SESSIONS.with(|sessions| {
        let mut sessions = sessions.borrow_mut();
        let entry = sessions.0.get_mut(&handle).ok_or(INVALID_HANDLE)?;
        if entry.close_only {
            return Err(Failure::new(
                CLOSED,
                "closed",
                "the session panicked earlier and accepts only termite_close",
            ));
        }
        match catch_unwind(AssertUnwindSafe(|| run(entry))) {
            Ok(result) => result,
            Err(payload) => {
                entry.close_only = true;
                Err(Failure::panic(payload.as_ref()))
            }
        }
    })
}

fn outcome_status(outcome: thread::Result<Outcome>) -> (Status, Option<Failure>) {
    match outcome {
        Ok(Ok(())) => (0, None),
        Ok(Err(failure)) => (failure.status, Some(failure)),
        Err(payload) => (PANIC, Some(Failure::panic(payload.as_ref()))),
    }
}

/// Run a call that keeps no error detail.
fn boundary(run: impl FnOnce() -> Outcome) -> Status {
    outcome_status(catch_unwind(AssertUnwindSafe(run))).0
}

/// Run a call on the session `handle` (the C function `op`) and replace the
/// session's error detail with its outcome. A call from a thread that does
/// not own the session, or with a handle no session has, finds no entry in
/// this thread's registry and records nothing.
fn session_boundary(handle: Handle, op: &str, run: impl FnOnce() -> Outcome) -> Status {
    let (status, failure) = outcome_status(catch_unwind(AssertUnwindSafe(run)));
    SESSIONS.with(|sessions| {
        if let Some(entry) = sessions.borrow_mut().0.get_mut(&handle) {
            entry.last_error = failure
                .as_ref()
                .map_or_else(Vec::new, |failure| failure.encode(op));
        }
    });
    status
}

/// Run an open or close call (the C function `op`) and replace the calling
/// thread's error detail, which `termite_last_error` reports for handle 0.
fn thread_boundary(op: &str, run: impl FnOnce() -> Outcome) -> Status {
    let (status, failure) = outcome_status(catch_unwind(AssertUnwindSafe(run)));
    let detail = failure
        .as_ref()
        .map_or_else(Vec::new, |failure| failure.encode(op));
    // While the thread exits the slot may be gone; nothing can read it then.
    let _ = THREAD_ERROR.try_with(|slot| *slot.borrow_mut() = detail);
    status
}

fn map_error(error: Error) -> Failure {
    let status = match &error {
        Error::InvalidSize
        | Error::InvalidMarkup(_)
        | Error::NotHeadless
        | Error::InvalidTask
        | Error::InvalidMotion
        | Error::InvalidFocus(_)
        | Error::InvalidScreen
        | Error::InvalidCommand
        | Error::InvalidKeymap
        | Error::InvalidBreakpoints
        | Error::InvalidReactive(_)
        | Error::InvalidTheme
        | Error::InvalidSyntax(_)
        | Error::InvalidImage(_)
        | Error::WorkerLimit => INVALID_ARGUMENT,
        Error::InvalidView(_) | Error::InvalidStyle(_) => INVALID_VIEW,
        Error::Closed => CLOSED,
        Error::UnsupportedOperation(_) => UNSUPPORTED,
        _ => TERMINAL_ERROR,
    };
    // The kind is the snake_case name of the variant, and is frozen.
    let kind = match &error {
        Error::InvalidView(_) => "invalid_view",
        Error::InvalidStyle(_) => "invalid_style",
        Error::InvalidMarkup(_) => "invalid_markup",
        Error::InvalidTheme => "invalid_theme",
        Error::InvalidSize => "invalid_size",
        Error::UnsupportedOperation(_) => "unsupported_operation",
        Error::InvalidTask => "invalid_task",
        Error::InvalidMotion => "invalid_motion",
        Error::InvalidFocus(_) => "invalid_focus",
        Error::InvalidScreen => "invalid_screen",
        Error::InvalidCommand => "invalid_command",
        Error::InvalidKeymap => "invalid_keymap",
        Error::InvalidBreakpoints => "invalid_breakpoints",
        Error::InvalidReactive(_) => "invalid_reactive",
        Error::InvalidSyntax(_) => "invalid_syntax",
        Error::InvalidImage(_) => "invalid_image",
        Error::WorkerLimit => "worker_limit",
        Error::Closed => "closed",
        Error::NotHeadless => "not_headless",
        Error::TerminalInUse => "terminal_in_use",
        Error::NoTerminal => "no_terminal",
        Error::Io(_) => "io",
        _ => "terminal_error",
    };
    Failure::new(status, kind, most_specific(&error))
}

/// The wrapped error's text, or the error's own: the text scene protocol
/// replies carry.
fn most_specific(error: &dyn std::error::Error) -> String {
    error
        .source()
        .map_or_else(|| error.to_string(), ToString::to_string)
}

fn map_document_error(error: DocumentError) -> Failure {
    let kind = match error {
        DocumentError::Runtime(error) => return map_error(error),
        DocumentError::Syntax(_) => "invalid_request",
        DocumentError::Markup(_) => "invalid_markup",
        DocumentError::InvalidColor(_) => "invalid_color",
        DocumentError::InvalidLogHighlight(_) => "invalid_pattern",
        _ => "invalid_request",
    };
    Failure::new(INVALID_ARGUMENT, kind, most_specific(&error))
}

/// Check a request document's length and decode it as UTF-8.
unsafe fn document<'a>(input: *const u8, length: usize) -> Outcome<&'a str> {
    if input.is_null() || length == 0 || length > MAX_DOCUMENT_BYTES {
        return Err(Failure::new(
            INVALID_ARGUMENT,
            "invalid_argument",
            "a document has 1 to 1,048,576 bytes",
        ));
    }
    str::from_utf8(unsafe { slice::from_raw_parts(input, length) }).map_err(|error| {
        Failure::new(
            INVALID_UTF8,
            "invalid_utf8",
            format!("the document is not UTF-8: {error}"),
        )
    })
}

/// The `op` of a request that is a JSON object with a string `op`.
fn request_op(request: &str) -> Option<String> {
    match serde_json::from_str::<serde_json::Value>(request).ok()? {
        serde_json::Value::Object(mut fields) => match fields.remove("op")? {
            serde_json::Value::String(op) => Some(op),
            _ => None,
        },
        _ => None,
    }
}

/// The C ABI version: the major version in the high 16 bits and the minor version in the low 16 bits.
#[unsafe(no_mangle)]
pub extern "C" fn termite_abi_version() -> u32 {
    (1 << 16) | 150
}

/// The capability bits this library supports (`TERMITE_CAP_*` in `termite.h`).
#[unsafe(no_mangle)]
pub extern "C" fn termite_capabilities() -> u64 {
    (1 << 63) - 1
}

/// # Safety
/// The input must be readable for `length` bytes and remain immutable for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn termite_runtime(
    handle: Handle,
    input: *const u8,
    length: usize,
) -> Status {
    session_boundary(handle, "termite_runtime", || {
        with_entry(handle, |entry| {
            entry.runtime_reply.clear();
            let request = unsafe { document(input, length) }?;
            let reply =
                termite::document::execute(&mut entry.session, request).map_err(|error| {
                    let mut failure = map_document_error(error);
                    failure.op = request_op(request);
                    failure
                })?;
            entry.runtime_reply = reply.to_string().into_bytes();
            Ok(())
        })
    })
}

/// # Safety
/// Same output pointer and size-query contract as termite_snapshot.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn termite_runtime_reply(
    handle: Handle,
    output: *mut u8,
    capacity: usize,
    required: *mut usize,
) -> Status {
    session_boundary(handle, "termite_runtime_reply", || {
        with_entry(handle, |entry| unsafe {
            Ok(copy_output(
                &entry.runtime_reply,
                output,
                capacity,
                required,
            )?)
        })
    })
}

/// # Safety
/// `output` must point to writable storage for a handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn termite_open(
    headless: u32,
    columns: u16,
    rows: u16,
    output: *mut Handle,
) -> Status {
    thread_boundary("termite_open", || {
        if output.is_null() {
            return Err(INVALID_ARGUMENT.into());
        }
        unsafe { output.write(0) };
        let session = match headless {
            0 => Session::live(Theme::default()),
            1 => Session::headless(Size::new(columns, rows), Theme::default()),
            _ => {
                return Err(Failure::new(
                    INVALID_ARGUMENT,
                    "invalid_argument",
                    "headless is 0 or 1",
                ));
            }
        }
        .map_err(map_error)?;
        unsafe { output.write(register_session(session)?) };
        Ok(())
    })
}

/// # Safety
/// Output must be writable. An options document must be readable and immutable for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn termite_open_with_options(
    input: *const u8,
    length: usize,
    output: *mut Handle,
) -> Status {
    thread_boundary("termite_open_with_options", || {
        if output.is_null() {
            return Err(INVALID_ARGUMENT.into());
        }
        unsafe { output.write(0) };
        let request = unsafe { document(input, length) }?;
        let session = termite::document::open(request).map_err(map_document_error)?;
        unsafe { output.write(register_session(session)?) };
        Ok(())
    })
}

fn register_session(session: Session) -> Fallible<Handle> {
    // try_update is newer than the workspace minimum Rust version.
    #[allow(deprecated)]
    let handle = NEXT_HANDLE
        .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |value| {
            value.checked_add(1)
        })
        .map_err(|_| INVALID_HANDLE)?;
    SESSIONS.with(|sessions| {
        sessions.borrow_mut().0.insert(
            handle,
            Entry {
                session,
                snapshot: Vec::new(),
                drawn_frame: None,
                attributed_snapshot: None,
                runtime_reply: Vec::new(),
                last_error: Vec::new(),
                close_only: false,
            },
        );
    });
    owners().insert(handle, thread::current().id());
    Ok(handle)
}

/// Close the session `handle` and restore its terminal. Call it on the thread that opened the session.
#[unsafe(no_mangle)]
pub extern "C" fn termite_close(handle: Handle) -> Status {
    thread_boundary("termite_close", || {
        owner_check(handle)?;
        let entry = SESSIONS.with(|sessions| sessions.borrow_mut().0.remove(&handle));
        owners().remove(&handle);
        wakers().remove(&handle);
        entry
            .ok_or(INVALID_HANDLE)?
            .session
            .close()
            .map_err(map_error)
    })
}

/// # Safety
/// `nodes` and its nonempty text inputs must be readable for their declared lengths.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn termite_submit(
    handle: Handle,
    nodes: *const TermiteNode,
    count: u32,
) -> Status {
    session_boundary(handle, "termite_submit", || {
        with_entry(handle, |entry| {
            let tree = unsafe { wire::tree(nodes, count) }?;
            entry.session.submit(tree).map_err(map_error)
        })
    })
}

/// Queue a basic input (`TERMITE_TAB` through `TERMITE_POINTER`) on a headless session; `columns` and `rows` carry a resize size or a pointer cell.
#[unsafe(no_mangle)]
// The legacy C view keeps the Rust basic input model, deprecated since 0.6.
#[allow(deprecated)]
pub extern "C" fn termite_inject(handle: Handle, kind: u32, columns: u16, rows: u16) -> Status {
    session_boundary(handle, "termite_inject", || {
        with_entry(handle, |entry| {
            entry
                .session
                .inject(wire::input(kind, columns, rows)?)
                .map_err(map_error)
        })
    })
}

/// # Safety
/// `output` must point to writable storage for one event.
#[unsafe(no_mangle)]
#[allow(deprecated)]
pub unsafe extern "C" fn termite_poll(
    handle: Handle,
    timeout_ms: u32,
    output: *mut TermiteEvent,
) -> Status {
    session_boundary(handle, "termite_poll", || {
        with_entry(handle, |entry| {
            if output.is_null() {
                return Err(INVALID_ARGUMENT.into());
            }
            let event = entry
                .session
                .poll(Duration::from_millis(u64::from(timeout_ms)))
                .map_err(map_error)?;
            unsafe { output.write(wire::event(event)) };
            Ok(())
        })
    })
}

/// ABI 1.136. Owner thread: enable cross-thread wakeups and write the
/// session's waker id, which `termite_wake` and `termite_post` accept from
/// any thread until the session closes.
///
/// # Safety
/// `output` must point to writable storage for one waker id.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn termite_waker(handle: Handle, output: *mut Handle) -> Status {
    session_boundary(handle, "termite_waker", || {
        if output.is_null() {
            return Err(INVALID_ARGUMENT.into());
        }
        unsafe { output.write(0) };
        with_entry(handle, |entry| {
            let waker = entry.session.waker();
            wakers().entry(handle).or_insert(waker);
            unsafe { output.write(handle) };
            Ok(())
        })
    })
}

/// ABI 1.136. Any thread: interrupt a blocking poll and make the wait
/// handle ready.
#[unsafe(no_mangle)]
pub extern "C" fn termite_wake(waker: Handle) -> Status {
    boundary(|| {
        if lookup_waker(waker)?.wake() {
            Ok(())
        } else {
            Err(CLOSED.into())
        }
    })
}

/// ABI 1.136. Any thread: queue a tagged message with an optional UTF-8
/// payload of at most 1 MiB for the owner's `poll_posted` operation.
///
/// # Safety
/// A non-null `payload` must be readable for `length` bytes during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn termite_post(
    waker: Handle,
    tag: u64,
    payload: *const u8,
    length: usize,
) -> Status {
    boundary(|| {
        let text = if payload.is_null() {
            if length != 0 {
                return Err(INVALID_ARGUMENT.into());
            }
            None
        } else {
            if length > termite::MAX_POSTED_PAYLOAD {
                return Err(INVALID_ARGUMENT.into());
            }
            let bytes = unsafe { slice::from_raw_parts(payload, length) };
            Some(str::from_utf8(bytes).map_err(|_| INVALID_UTF8)?.to_owned())
        };
        lookup_waker(waker)?.post(tag, text).map_err(|error| {
            Failure::from(match error {
                termite::PostError::Closed => CLOSED,
                termite::PostError::Full => QUEUE_FULL,
                termite::PostError::TooLarge => INVALID_ARGUMENT,
                // A refusal newer than this library's ABI minor.
                _ => UNSUPPORTED,
            })
        })
    })
}

/// ABI 1.136. Owner thread: write the OS readiness handle, a file
/// descriptor on Unix or an event HANDLE on Windows.
///
/// # Safety
/// `output` must point to writable storage for one `intptr_t`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn termite_wait_handle(handle: Handle, output: *mut isize) -> Status {
    session_boundary(handle, "termite_wait_handle", || {
        if output.is_null() {
            return Err(INVALID_ARGUMENT.into());
        }
        unsafe { output.write(-1) };
        with_entry(handle, |entry| {
            let raw = wait_handle(&mut entry.session)?;
            unsafe { output.write(raw) };
            Ok(())
        })
    })
}

#[cfg(unix)]
fn wait_handle(session: &mut Session) -> Outcome<isize> {
    session
        .wait_handle()
        .map(|fd| fd as isize)
        .map_err(map_error)
}

#[cfg(windows)]
fn wait_handle(session: &mut Session) -> Outcome<isize> {
    session
        .wait_handle()
        .map(|handle| handle as isize)
        .map_err(map_error)
}

#[cfg(not(any(unix, windows)))]
fn wait_handle(_: &mut Session) -> Outcome<isize> {
    Err(Failure::new(
        UNSUPPORTED,
        "unsupported",
        "this platform has no wait handles",
    ))
}

/// ABI 1.136. Owner thread: write the milliseconds (rounded up) until the
/// session needs servicing, or -1 when no deadline is scheduled.
///
/// # Safety
/// `output` must point to writable storage for one `int64_t`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn termite_next_deadline_ms(handle: Handle, output: *mut i64) -> Status {
    session_boundary(handle, "termite_next_deadline_ms", || {
        if output.is_null() {
            return Err(INVALID_ARGUMENT.into());
        }
        unsafe { output.write(-1) };
        with_entry(handle, |entry| {
            let deadline = entry.session.next_deadline().map_err(map_error)?;
            let millis = deadline.map_or(-1, |deadline| {
                let rounded = deadline.as_millis()
                    + u128::from(!deadline.subsec_nanos().is_multiple_of(1_000_000));
                i64::try_from(rounded).unwrap_or(i64::MAX)
            });
            unsafe { output.write(millis) };
            Ok(())
        })
    })
}

/// ABI 1.136. The event-loop calls this library supports.
#[unsafe(no_mangle)]
pub extern "C" fn termite_event_loop_features() -> u64 {
    let handle = if cfg!(unix) {
        LOOP_WAIT_FD
    } else if cfg!(windows) {
        LOOP_WAIT_HANDLE
    } else {
        0
    };
    LOOP_WAKE | LOOP_POST | LOOP_NEXT_DEADLINE | handle
}

/// Lay out and paint the view, writing it to a live terminal.
#[unsafe(no_mangle)]
pub extern "C" fn termite_draw(handle: Handle) -> Status {
    session_boundary(handle, "termite_draw", || {
        with_entry(handle, |entry| {
            let frame = entry.session.draw().map_err(map_error)?;
            entry.snapshot = frame.snapshot_bytes();
            entry.drawn_frame = Some(frame);
            entry.attributed_snapshot = None;
            Ok(())
        })
    })
}

/// # Safety
/// `required` must point to one writable length. A non-null `output` must be
/// writable for `capacity` bytes and must not overlap `required`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn termite_snapshot(
    handle: Handle,
    output: *mut u8,
    capacity: usize,
    required: *mut usize,
) -> Status {
    session_boundary(handle, "termite_snapshot", || {
        with_entry(handle, |entry| unsafe {
            Ok(copy_output(&entry.snapshot, output, capacity, required)?)
        })
    })
}

/// # Safety
/// `required` must point to one writable length. A non-null `output` must be
/// writable for `capacity` bytes and must not overlap `required`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn termite_snapshot_attributed(
    handle: Handle,
    output: *mut u8,
    capacity: usize,
    required: *mut usize,
) -> Status {
    session_boundary(handle, "termite_snapshot_attributed", || {
        with_entry(handle, |entry| {
            let bytes = entry.attributed_snapshot.get_or_insert_with(|| {
                entry
                    .drawn_frame
                    .as_ref()
                    .map(RenderedFrame::snapshot_attributed_bytes)
                    .unwrap_or_default()
            });
            Ok(unsafe { copy_output(bytes, output, capacity, required) }?)
        })
    })
}

/// A generated Tree-sitter parser entry point, such as `tree_sitter_json`.
pub type SyntaxLanguageEntry = unsafe extern "C" fn() -> *const ();

/// # Safety
/// `name` must be readable for `length` bytes. `language` must be a trusted
/// generated parser entry point. Its code and grammar storage must remain
/// valid until the grammar is removed or the session is closed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn termite_register_syntax_grammar(
    handle: Handle,
    name: *const u8,
    length: usize,
    language: Option<SyntaxLanguageEntry>,
) -> Status {
    session_boundary(handle, "termite_register_syntax_grammar", || {
        with_entry(handle, |entry| {
            if name.is_null() || length == 0 || length > 64 {
                return Err(Failure::new(
                    INVALID_ARGUMENT,
                    "invalid_argument",
                    "a grammar name has 1 to 64 bytes",
                ));
            }
            let name = str::from_utf8(unsafe { slice::from_raw_parts(name, length) })
                .map_err(|_| INVALID_UTF8)?;
            let language = language.ok_or(INVALID_ARGUMENT)?;
            register_grammar(&mut entry.session, name, language)
        })
    })
}

#[cfg(feature = "syntax")]
fn register_grammar(session: &mut Session, name: &str, language: SyntaxLanguageEntry) -> Outcome {
    // SAFETY: the caller guarantees a generated parser entry point.
    let language = unsafe { termite::SyntaxLanguageFn::from_raw(language) };
    session
        .register_syntax_grammar(name, language)
        .map_err(map_error)
}

#[cfg(not(feature = "syntax"))]
fn register_grammar(_: &mut Session, _: &str, _: SyntaxLanguageEntry) -> Outcome {
    Err(Failure::new(
        UNSUPPORTED,
        "unsupported",
        "this library was built without the syntax feature",
    ))
}

/// ABI 1.150. Copy the detail of the last call on the session `handle`
/// (owner thread), or of the calling thread's last open or close when
/// `handle` is 0: a JSON object with `status`, `kind`, `op` and `message`.
/// After a successful call there is no detail and `required` is 0.
///
/// # Safety
/// Same output pointer and size-query contract as termite_snapshot.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn termite_last_error(
    handle: Handle,
    output: *mut u8,
    capacity: usize,
    required: *mut usize,
) -> Status {
    boundary(|| {
        if handle == 0 {
            let copy = THREAD_ERROR.with(|detail| unsafe {
                copy_output(&detail.borrow(), output, capacity, required)
            });
            return Ok(copy?);
        }
        owner_check(handle)?;
        // A close-only session still reports the detail of its panic.
        let copy = SESSIONS.with(|sessions| {
            let sessions = sessions.borrow();
            let entry = sessions.0.get(&handle).ok_or(INVALID_HANDLE)?;
            unsafe { copy_output(&entry.last_error, output, capacity, required) }
        });
        Ok(copy?)
    })
}

unsafe fn copy_output(
    bytes: &[u8],
    output: *mut u8,
    capacity: usize,
    required: *mut usize,
) -> Fallible<()> {
    if required.is_null() {
        return Err(INVALID_ARGUMENT);
    }
    unsafe { required.write(bytes.len()) };
    if output.is_null() {
        return if capacity == 0 {
            Ok(())
        } else {
            Err(INVALID_ARGUMENT)
        };
    }
    if capacity < bytes.len() {
        return Err(BUFFER_TOO_SMALL);
    }
    unsafe { ptr::copy_nonoverlapping(bytes.as_ptr(), output, bytes.len()) };
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    // Link the separately built caller grammar's C entry point.
    use tree_sitter_powershell as _;

    unsafe extern "C" {
        fn tree_sitter_powershell() -> *const ();
    }

    fn runtime_reply(handle: Handle, input: &str) -> Result<String, Status> {
        let status = unsafe { termite_runtime(handle, input.as_ptr(), input.len()) };
        if status != 0 {
            return Err(status);
        }
        let mut length = 0;
        let query = unsafe { termite_runtime_reply(handle, ptr::null_mut(), 0, &mut length) };
        assert!(query == 0 || query == BUFFER_TOO_SMALL);
        let mut bytes = vec![0; length];
        let copy =
            unsafe { termite_runtime_reply(handle, bytes.as_mut_ptr(), bytes.len(), &mut length) };
        assert_eq!(copy, 0);
        Ok(String::from_utf8(bytes).unwrap())
    }

    #[test]
    fn caller_grammar_registration_validates_its_inputs() {
        let mut handle = 0;
        assert_eq!(unsafe { termite_open(1, 12, 1, &mut handle) }, 0);
        let entry: SyntaxLanguageEntry = tree_sitter_powershell;
        let register = |name: &[u8], language| unsafe {
            termite_register_syntax_grammar(handle, name.as_ptr(), name.len(), language)
        };
        assert_eq!(
            unsafe { termite_register_syntax_grammar(handle, ptr::null(), 4, Some(entry)) },
            INVALID_ARGUMENT
        );
        assert_eq!(register(b"pwsh", None), INVALID_ARGUMENT);
        assert_eq!(register(b"\xff", Some(entry)), INVALID_UTF8);
        assert_eq!(
            unsafe { termite_register_syntax_grammar(0, b"x".as_ptr(), 1, Some(entry)) },
            INVALID_HANDLE
        );
        let catalog = runtime_reply(handle, r#"{"op":"syntax_catalog"}"#).unwrap();
        if cfg!(feature = "syntax") {
            assert!(catalog.starts_with(r#"{"available":true"#), "{catalog}");
            assert_eq!(register(b"json", Some(entry)), INVALID_ARGUMENT);
            assert_eq!(register(b"pwsh", Some(entry)), 0);
            assert!(
                runtime_reply(handle, r#"{"op":"syntax_catalog"}"#)
                    .unwrap()
                    .contains(
                        r#"{"abi":15,"name":"pwsh","packaged":false,"packaged_query":false}"#
                    )
            );
            for request in [
                r#"{"op":"define_syntax_theme","name":"t","styles":{"variable":{"foreground":259}}}"#,
                r#"{"op":"define_syntax_profile","name":"p","grammar":"pwsh","theme":"t","query":"(variable) @variable"}"#,
                r#"{"op":"submit","root":{"kind":"editor","mode":"document","key":1,"value":"$a = 1","rows":1,"options":{"syntax_profile":"p"}}}"#,
            ] {
                runtime_reply(handle, request).unwrap();
            }
            assert_eq!(termite_draw(handle), 0);
            let cell =
                runtime_reply(handle, r#"{"op":"inspect_cell","column":0,"row":0}"#).unwrap();
            assert!(cell.contains(r#""foreground":259"#), "{cell}");
            // Removal is rejected while the grammar is referenced.
            assert_eq!(
                runtime_reply(handle, r#"{"op":"remove_syntax_grammar","name":"pwsh"}"#),
                Err(INVALID_ARGUMENT)
            );
        } else {
            assert_eq!(
                catalog,
                r#"{"available":false,"grammars":[],"profiles":[],"themes":[]}"#
            );
            assert_eq!(register(b"pwsh", Some(entry)), UNSUPPORTED);
        }
        assert_eq!(termite_close(handle), 0);
    }

    #[test]
    fn attributed_snapshot_uses_the_last_draw_and_two_pass_copy() {
        let mut handle = 0;
        assert_eq!(unsafe { termite_open(1, 2, 1, &mut handle) }, 0);
        let mut length = usize::MAX;
        let query = |length: &mut usize| unsafe {
            termite_snapshot_attributed(handle, ptr::null_mut(), 0, length)
        };
        assert_eq!(query(&mut length), 0);
        assert_eq!(length, 0);
        let send = |input: &str| unsafe { termite_runtime(handle, input.as_ptr(), input.len()) };
        assert_eq!(
            send(r#"{"op":"submit","root":{"kind":"label","key":1,"text":"界"}}"#),
            0
        );
        assert_eq!(
            send(r#"{"op":"stylesheet","css":"label { text-style: italic; }"}"#),
            0
        );
        assert_eq!(termite_draw(handle), 0);
        assert_eq!(query(&mut length), 0);
        assert_eq!(length, 55);
        let mut bytes = vec![0xff; length];
        assert_eq!(
            unsafe {
                termite_snapshot_attributed(
                    handle,
                    bytes.as_mut_ptr(),
                    bytes.len() - 1,
                    &mut length,
                )
            },
            BUFFER_TOO_SMALL
        );
        assert!(bytes.iter().all(|&byte| byte == 0xff));
        assert_eq!(
            send(r#"{"op":"stylesheet","css":"label { text-style: none; }"}"#),
            0
        );
        let copy = |bytes: &mut [u8], length: &mut usize| unsafe {
            termite_snapshot_attributed(handle, bytes.as_mut_ptr(), bytes.len(), length)
        };
        assert_eq!(copy(&mut bytes, &mut length), 0);
        assert_eq!(&bytes[..10], b"TMAS\x01\x00\x02\x00\x01\x00");
        assert_eq!(&bytes[21..23], &[2, 0]);
        assert_eq!(&bytes[45..47], &[2, 0]);
        assert_eq!(termite_draw(handle), 0);
        assert_eq!(copy(&mut bytes, &mut length), 0);
        assert_eq!(&bytes[21..23], &[0, 0]);
        assert_eq!(termite_close(handle), 0);
    }

    #[test]
    fn feature_catalog_extends_the_legacy_mask() {
        let mut handle = 0;
        assert_eq!(unsafe { termite_open(1, 1, 1, &mut handle) }, 0);
        let request = br#"{"op":"feature_capabilities"}"#;
        assert_eq!(
            unsafe { termite_runtime(handle, request.as_ptr(), request.len()) },
            0
        );
        let mut length = 0;
        assert_eq!(
            unsafe { termite_runtime_reply(handle, ptr::null_mut(), 0, &mut length) },
            0
        );
        let mut reply = vec![0; length];
        assert_eq!(
            unsafe { termite_runtime_reply(handle, reply.as_mut_ptr(), length, &mut length) },
            0
        );
        let features = termite::document::feature_capabilities();
        let quoted: Vec<_> = features.iter().map(|name| format!("\"{name}\"")).collect();
        let expected = format!(r#"{{"features":[{}]}}"#, quoted.join(","));
        assert_eq!(str::from_utf8(&reply), Ok(expected.as_str()));
        let legacy = termite::document::LEGACY_FEATURES;
        assert_eq!(termite_capabilities(), (1 << legacy.len()) - 1);
        assert!(legacy.iter().all(|name| features.contains(name)));
        assert_eq!(
            features.len(),
            legacy.len() + termite::document::NAMED_FEATURES.len()
        );
        assert_eq!(termite_close(handle), 0);
    }

    #[test]
    fn header_version_macros_match_the_library() {
        let header = include_str!("../include/termite.h");
        let define = |name: &str| -> u32 {
            let prefix = format!("#define {name} ");
            let line = header.lines().find_map(|line| line.strip_prefix(&prefix));
            line.unwrap_or_else(|| panic!("{name} missing"))
                .trim()
                .parse()
                .unwrap()
        };
        let version = termite_abi_version();
        assert_eq!(define("TERMITE_ABI_MAJOR"), version >> 16);
        assert_eq!(define("TERMITE_ABI_MINOR"), version & 0xFFFF);
        // The mask is complete: bit 63 stays reserved and zero for ABI 1.
        assert_eq!(termite_capabilities() >> 63, 0);
        assert!(!header.contains("UINT64_C(9223372036854775808)"));
    }

    #[test]
    fn wakers_interrupt_blocking_polls_and_post_from_other_threads() {
        let mut handle = 0;
        assert_eq!(unsafe { termite_open(1, 10, 2, &mut handle) }, 0);
        assert_eq!(termite_wake(handle), INVALID_HANDLE);
        assert_eq!(
            unsafe { termite_waker(handle, ptr::null_mut()) },
            INVALID_ARGUMENT
        );
        let mut waker = 0;
        assert_eq!(unsafe { termite_waker(handle, &mut waker) }, 0);
        assert_ne!(waker, 0);
        let mut again = 0;
        assert_eq!(unsafe { termite_waker(handle, &mut again) }, 0);
        assert_eq!(again, waker);
        // Owner-thread calls stay on the owner; the waker works anywhere.
        let remote = thread::spawn(move || {
            let mut other = 0;
            let wrong = unsafe { termite_waker(handle, &mut other) };
            thread::sleep(Duration::from_millis(30));
            (wrong, termite_wake(waker))
        });
        let mut event = TermiteEvent {
            action: 0,
            kind: 99,
            columns: 0,
            rows: 0,
        };
        let started = std::time::Instant::now();
        assert_eq!(unsafe { termite_poll(handle, 30_000, &mut event) }, 0);
        assert!(started.elapsed() < Duration::from_secs(10));
        assert_eq!(event.kind, 0);
        assert_eq!(remote.join().unwrap(), (WRONG_THREAD, 0));

        let posters: Vec<_> = (0..4_u64)
            .map(|sender| {
                thread::spawn(move || {
                    for sequence in 0..250_u64 {
                        let payload = format!("n{sequence}");
                        let status = unsafe {
                            termite_post(
                                waker,
                                sender << 32 | sequence,
                                payload.as_ptr(),
                                payload.len(),
                            )
                        };
                        assert_eq!(status, 0);
                    }
                })
            })
            .collect();
        for poster in posters {
            poster.join().unwrap();
        }
        let mut next = [0_u64; 4];
        loop {
            let reply = runtime_reply(handle, r#"{"op":"poll_posted"}"#).unwrap();
            if reply == "null" {
                break;
            }
            let value: serde_json::Value = serde_json::from_str(&reply).unwrap();
            let tag = value["tag"].as_u64().unwrap();
            let (sender, sequence) = ((tag >> 32) as usize, tag & 0xFFFF_FFFF);
            assert_eq!(sequence, next[sender]);
            assert_eq!(value["payload"], format!("n{sequence}"));
            next[sender] += 1;
        }
        assert_eq!(next, [250; 4]);

        // Payload validation.
        assert_eq!(
            unsafe { termite_post(waker, 1, ptr::null(), 3) },
            INVALID_ARGUMENT
        );
        let invalid = [0xFF_u8];
        assert_eq!(
            unsafe { termite_post(waker, 1, invalid.as_ptr(), 1) },
            INVALID_UTF8
        );
        assert_eq!(unsafe { termite_post(waker, 1, ptr::null(), 0) }, 0);
        assert_eq!(
            runtime_reply(handle, r#"{"op":"poll_posted"}"#).unwrap(),
            r#"{"tag":1}"#
        );
        assert_eq!(termite_close(handle), 0);
        assert_eq!(termite_wake(waker), INVALID_HANDLE);
        assert_eq!(
            unsafe { termite_post(waker, 1, ptr::null(), 0) },
            INVALID_HANDLE
        );
    }

    #[test]
    fn wait_handles_and_deadlines_follow_the_session() {
        let mut handle = 0;
        assert_eq!(unsafe { termite_open(1, 10, 2, &mut handle) }, 0);
        let core = LOOP_WAKE | LOOP_POST | LOOP_NEXT_DEADLINE;
        assert_eq!(termite_event_loop_features() & core, core);
        let mut deadline = 0;
        assert_eq!(
            unsafe { termite_next_deadline_ms(handle, &mut deadline) },
            0
        );
        assert_eq!(deadline, -1);
        runtime_reply(
            handle,
            r#"{"op":"submit","root":{"kind":"label","key":1,"text":"x"}}"#,
        )
        .unwrap();
        runtime_reply(
            handle,
            r#"{"op":"timer","owner":1,"delay_ms":1500,"action":3}"#,
        )
        .unwrap();
        assert_eq!(
            unsafe { termite_next_deadline_ms(handle, &mut deadline) },
            0
        );
        assert_eq!(deadline, 1500);
        let mut raw = 0;
        assert_eq!(unsafe { termite_wait_handle(handle, &mut raw) }, 0);
        if cfg!(unix) {
            assert_eq!(termite_event_loop_features() & LOOP_WAIT_FD, LOOP_WAIT_FD);
            assert!(raw >= 0);
        } else if cfg!(windows) {
            assert_eq!(
                termite_event_loop_features() & LOOP_WAIT_HANDLE,
                LOOP_WAIT_HANDLE
            );
            assert_ne!(raw, 0);
        }
        let other = thread::spawn(move || {
            let mut raw = 0;
            let mut deadline = 0;
            unsafe {
                (
                    termite_wait_handle(handle, &mut raw),
                    termite_next_deadline_ms(handle, &mut deadline),
                )
            }
        });
        assert_eq!(other.join().unwrap(), (WRONG_THREAD, WRONG_THREAD));
        assert_eq!(termite_close(handle), 0);
        assert_eq!(
            unsafe { termite_wait_handle(handle, &mut raw) },
            INVALID_HANDLE
        );
    }

    #[test]
    fn mutation_unwind_makes_session_close_only() {
        let mut handle = 0;
        assert_eq!(unsafe { termite_open(1, 1, 1, &mut handle) }, 0);
        assert_eq!(
            boundary(|| with_entry(handle, |_| panic!("test unwind"))),
            PANIC
        );
        assert_eq!(termite_draw(handle), CLOSED);
        assert_eq!(termite_close(handle), 0);
        assert_eq!(termite_draw(handle), INVALID_HANDLE);
    }

    /// The detail `termite_last_error` reports, read in two passes, or
    /// `None` when there is none.
    fn last_error(handle: Handle) -> Result<Option<serde_json::Value>, Status> {
        let mut length = usize::MAX;
        let query = unsafe { termite_last_error(handle, ptr::null_mut(), 0, &mut length) };
        if query != 0 {
            return Err(query);
        }
        if length == 0 {
            return Ok(None);
        }
        let mut bytes = vec![0; length];
        let copy =
            unsafe { termite_last_error(handle, bytes.as_mut_ptr(), bytes.len(), &mut length) };
        assert_eq!(copy, 0);
        assert_eq!(length, bytes.len());
        Ok(Some(serde_json::from_slice(&bytes).unwrap()))
    }

    fn detail(handle: Handle) -> serde_json::Value {
        last_error(handle).unwrap().expect("a detail")
    }

    #[test]
    fn last_error_explains_a_rejected_request_until_the_next_call() {
        let mut handle = 0;
        assert_eq!(unsafe { termite_open(1, 8, 1, &mut handle) }, 0);
        assert_eq!(last_error(handle), Ok(None));
        assert_eq!(
            runtime_reply(handle, r#"{"op":"submit","root":{"kind":"lable","key":1}}"#),
            Err(INVALID_ARGUMENT)
        );
        let rejected = detail(handle);
        assert_eq!(rejected["status"], INVALID_ARGUMENT);
        assert_eq!(rejected["kind"], "invalid_request");
        assert_eq!(rejected["op"], "submit");
        let message = rejected["message"].as_str().unwrap();
        assert!(message.contains("lable"), "{message}");
        assert_eq!(rejected.as_object().unwrap().len(), 4);

        // Reading changes nothing; the size query and a short buffer follow
        // the two-pass contract.
        assert_eq!(detail(handle), rejected);
        let mut length = 0;
        let mut short = vec![0xff; 4];
        assert_eq!(
            unsafe { termite_last_error(handle, short.as_mut_ptr(), short.len(), &mut length) },
            BUFFER_TOO_SMALL
        );
        assert!(length > short.len());
        assert!(short.iter().all(|&byte| byte == 0xff));
        assert_eq!(
            unsafe { termite_last_error(handle, ptr::null_mut(), 1, &mut length) },
            INVALID_ARGUMENT
        );
        assert_eq!(
            unsafe { termite_last_error(handle, ptr::null_mut(), 0, ptr::null_mut()) },
            INVALID_ARGUMENT
        );

        // A runtime error names its variant; a request without an op names
        // the C function.
        assert_eq!(
            runtime_reply(handle, r#"{"op":"focus","key":404}"#),
            Err(INVALID_ARGUMENT)
        );
        let runtime = detail(handle);
        assert_eq!(
            (&runtime["kind"], &runtime["op"]),
            (&"invalid_focus".into(), &"focus".into())
        );
        assert_eq!(runtime_reply(handle, "[1]"), Err(INVALID_ARGUMENT));
        assert_eq!(detail(handle)["op"], "termite_runtime");
        let invalid = [0xff_u8];
        assert_eq!(
            unsafe { termite_runtime(handle, invalid.as_ptr(), 1) },
            INVALID_UTF8
        );
        assert_eq!(detail(handle)["kind"], "invalid_utf8");

        // Every other call on the session replaces the detail, and a
        // success clears it.
        assert_eq!(
            unsafe { termite_waker(handle, ptr::null_mut()) },
            INVALID_ARGUMENT
        );
        let waker = detail(handle);
        assert_eq!(
            (&waker["kind"], &waker["op"]),
            (&"invalid_argument".into(), &"termite_waker".into())
        );
        assert_eq!(termite_inject(handle, 99, 0, 0), INVALID_ARGUMENT);
        assert_eq!(detail(handle)["op"], "termite_inject");
        assert_eq!(termite_draw(handle), 0);
        assert_eq!(last_error(handle), Ok(None));

        // Another thread can neither read nor change the detail.
        assert_eq!(termite_inject(handle, 99, 0, 0), INVALID_ARGUMENT);
        let before = detail(handle);
        let other = thread::spawn(move || {
            (
                last_error(handle),
                termite_draw(handle),
                last_error(0).unwrap(),
            )
        });
        assert_eq!(
            other.join().unwrap(),
            (Err(WRONG_THREAD), WRONG_THREAD, None)
        );
        assert_eq!(detail(handle), before);

        assert_eq!(termite_close(handle), 0);
        assert_eq!(last_error(handle), Err(INVALID_HANDLE));
    }

    #[test]
    fn last_error_of_handle_zero_reports_the_threads_open_and_close() {
        let mut handle = 0;
        assert_eq!(
            unsafe { termite_open(2, 4, 1, &mut handle) },
            INVALID_ARGUMENT
        );
        assert_eq!(handle, 0);
        let open = detail(0);
        assert_eq!(open["op"], "termite_open");
        assert_eq!(open["kind"], "invalid_argument");
        assert_eq!(open["message"], "headless is 0 or 1");
        // The detail is per thread.
        assert_eq!(thread::spawn(|| last_error(0)).join().unwrap(), Ok(None));

        let options = br#"{"version":1,"options":{"backend":"telepathy"}}"#;
        assert_eq!(
            unsafe { termite_open_with_options(options.as_ptr(), options.len(), &mut handle) },
            INVALID_ARGUMENT
        );
        let rejected = detail(0);
        assert_eq!(rejected["op"], "termite_open_with_options");
        assert_eq!(rejected["kind"], "invalid_request");
        assert!(
            rejected["message"].as_str().unwrap().contains("telepathy"),
            "{rejected}"
        );

        assert_eq!(unsafe { termite_open(1, 4, 1, &mut handle) }, 0);
        assert_eq!(last_error(0), Ok(None));
        // Session calls keep their detail on the session, not the thread.
        assert_eq!(termite_inject(handle, 99, 0, 0), INVALID_ARGUMENT);
        assert_eq!(last_error(0), Ok(None));
        assert_eq!(termite_close(handle), 0);
        assert_eq!(termite_close(handle), INVALID_HANDLE);
        let close = detail(0);
        assert_eq!(
            (&close["status"], &close["kind"], &close["op"]),
            (
                &INVALID_HANDLE.into(),
                &"invalid_handle".into(),
                &"termite_close".into()
            )
        );
    }

    #[test]
    fn last_error_names_the_panic_of_a_close_only_session() {
        let mut handle = 0;
        assert_eq!(unsafe { termite_open(1, 1, 1, &mut handle) }, 0);
        let status = session_boundary(handle, "termite_draw", || {
            with_entry(handle, |_| panic!("test unwind"))
        });
        assert_eq!(status, PANIC);
        let panic = detail(handle);
        assert_eq!(
            (&panic["status"], &panic["kind"], &panic["op"]),
            (&PANIC.into(), &"panic".into(), &"termite_draw".into())
        );
        assert!(
            panic["message"].as_str().unwrap().contains("test unwind"),
            "{panic}"
        );
        assert_eq!(termite_draw(handle), CLOSED);
        let closed = detail(handle);
        assert_eq!(closed["kind"], "closed");
        assert!(
            closed["message"]
                .as_str()
                .unwrap()
                .contains("termite_close")
        );
        assert_eq!(termite_close(handle), 0);
    }
}
