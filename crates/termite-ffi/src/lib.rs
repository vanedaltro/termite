//! Termite's foreign API. Pointer contracts and layout are documented in termite.h.
mod wire;

use std::{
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

use termite::{Error, Session, Size, Theme};
pub use wire::{TermiteEvent, TermiteNode, TermiteStyle};

type Handle = u64;
type Status = i32;
type Fallible<T> = Result<T, Status>;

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
const MAX_DOCUMENT_BYTES: usize = 1_048_576;

static NEXT_HANDLE: AtomicU64 = AtomicU64::new(1);
static OWNERS: LazyLock<Mutex<HashMap<Handle, ThreadId>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

thread_local! {
    static SESSIONS: RefCell<Registry> = RefCell::new(Registry(HashMap::new()));
}

struct Entry {
    session: Session,
    snapshot: Vec<u8>,
    runtime_reply: Vec<u8>,
    close_only: bool,
}

struct Registry(HashMap<Handle, Entry>);

impl Drop for Registry {
    fn drop(&mut self) {
        let mut owners = owners();
        for handle in self.0.keys() {
            owners.remove(handle);
        }
    }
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

fn with_entry(handle: Handle, run: impl FnOnce(&mut Entry) -> Fallible<()>) -> Fallible<()> {
    owner_check(handle)?;
    SESSIONS.with(|sessions| {
        let mut sessions = sessions.borrow_mut();
        let entry = sessions.0.get_mut(&handle).ok_or(INVALID_HANDLE)?;
        if entry.close_only {
            return Err(CLOSED);
        }
        match catch_unwind(AssertUnwindSafe(|| run(entry))) {
            Ok(result) => result,
            Err(_) => {
                entry.close_only = true;
                Err(PANIC)
            }
        }
    })
}

fn boundary(run: impl FnOnce() -> Fallible<()>) -> Status {
    match catch_unwind(AssertUnwindSafe(run)) {
        Ok(Ok(())) => 0,
        Ok(Err(error)) => error,
        Err(_) => PANIC,
    }
}

fn map_error(error: Error) -> Status {
    match error {
        Error::InvalidSize
        | Error::InvalidMarkup(_)
        | Error::NotHeadless
        | Error::InvalidTask
        | Error::InvalidMotion
        | Error::InvalidFocus(_)
        | Error::InvalidScreen
        | Error::InvalidCommand
        | Error::InvalidReactive(_)
        | Error::InvalidTheme
        | Error::WorkerLimit => INVALID_ARGUMENT,
        Error::InvalidView(_) | Error::InvalidStyle(_) => INVALID_VIEW,
        Error::Closed => CLOSED,
        Error::UnsupportedOperation(_) => UNSUPPORTED,
        _ => TERMINAL_ERROR,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn termite_abi_version() -> u32 {
    (1 << 16) | 50
}

#[unsafe(no_mangle)]
pub extern "C" fn termite_capabilities() -> u64 {
    0x3ffffffffffff
}

/// # Safety
/// The input must be readable for `length` bytes and remain immutable for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn termite_runtime(
    handle: Handle,
    input: *const u8,
    length: usize,
) -> Status {
    boundary(|| {
        with_entry(handle, |entry| {
            entry.runtime_reply.clear();
            if input.is_null() || length == 0 || length > MAX_DOCUMENT_BYTES {
                return Err(INVALID_ARGUMENT);
            }
            let request = str::from_utf8(unsafe { slice::from_raw_parts(input, length) })
                .map_err(|_| INVALID_UTF8)?;
            let reply = termite::document::execute(&mut entry.session, request).map_err(
                |error| match error {
                    termite::document::DocumentError::Runtime(error) => map_error(error),
                    _ => INVALID_ARGUMENT,
                },
            )?;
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
    boundary(|| {
        with_entry(handle, |entry| unsafe {
            copy_output(&entry.runtime_reply, output, capacity, required)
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
    boundary(|| {
        if output.is_null() {
            return Err(INVALID_ARGUMENT);
        }
        unsafe { output.write(0) };
        let session = match headless {
            0 => Session::live(Theme::default()),
            1 => Session::headless(Size::new(columns, rows), Theme::default()),
            _ => return Err(INVALID_ARGUMENT),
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
    boundary(|| {
        if output.is_null() {
            return Err(INVALID_ARGUMENT);
        }
        unsafe { output.write(0) };
        if input.is_null() || length == 0 || length > MAX_DOCUMENT_BYTES {
            return Err(INVALID_ARGUMENT);
        }
        let request = str::from_utf8(unsafe { slice::from_raw_parts(input, length) })
            .map_err(|_| INVALID_UTF8)?;
        let session = termite::document::open(request).map_err(|error| match error {
            termite::document::DocumentError::Runtime(error) => map_error(error),
            _ => INVALID_ARGUMENT,
        })?;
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
                runtime_reply: Vec::new(),
                close_only: false,
            },
        );
    });
    owners().insert(handle, thread::current().id());
    Ok(handle)
}

#[unsafe(no_mangle)]
pub extern "C" fn termite_close(handle: Handle) -> Status {
    boundary(|| {
        owner_check(handle)?;
        let entry = SESSIONS.with(|sessions| sessions.borrow_mut().0.remove(&handle));
        owners().remove(&handle);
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
    boundary(|| {
        with_entry(handle, |entry| {
            let tree = unsafe { wire::tree(nodes, count) }?;
            entry.session.submit(tree).map_err(map_error)
        })
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn termite_inject(handle: Handle, kind: u32, columns: u16, rows: u16) -> Status {
    boundary(|| {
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
pub unsafe extern "C" fn termite_poll(
    handle: Handle,
    timeout_ms: u32,
    output: *mut TermiteEvent,
) -> Status {
    boundary(|| {
        with_entry(handle, |entry| {
            if output.is_null() {
                return Err(INVALID_ARGUMENT);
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

#[unsafe(no_mangle)]
pub extern "C" fn termite_draw(handle: Handle) -> Status {
    boundary(|| {
        with_entry(handle, |entry| {
            let frame = entry.session.draw().map_err(map_error)?;
            entry.snapshot = frame.snapshot_bytes();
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
    boundary(|| {
        with_entry(handle, |entry| unsafe {
            copy_output(&entry.snapshot, output, capacity, required)
        })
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
}
