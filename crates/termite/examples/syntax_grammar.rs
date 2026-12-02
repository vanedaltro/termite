//! Register a separately built grammar module and replay runtime requests.
//!
//! Usage: syntax_grammar <module> <entry symbol> < requests
//!
//! A line `register <name>` registers the module's parser entry point under
//! that name. Other lines are runtime documents. Each line prints the reply,
//! or `{"status":N}` with the C status for a registration or rejected document.

use std::{
    ffi::{CString, c_char, c_int, c_void},
    io::{self, BufRead, Write},
};

use termite::{
    Error, Session, Size, SyntaxLanguageFn, Theme,
    document::{self, DocumentError},
};

unsafe extern "C" {
    fn dlopen(path: *const c_char, mode: c_int) -> *mut c_void;
    fn dlsym(module: *mut c_void, symbol: *const c_char) -> *mut c_void;
}

const RTLD_NOW: c_int = 2;

/// The C status for a rejected request, as termite_runtime reports it.
fn status(error: &DocumentError) -> u8 {
    match error {
        DocumentError::Runtime(Error::InvalidView(_) | Error::InvalidStyle(_)) => 5,
        DocumentError::Runtime(Error::UnsupportedOperation(_)) => 10,
        _ => 1,
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [path, symbol] = arguments.as_slice() else {
        return Err("usage: syntax_grammar <module> <entry symbol>".into());
    };
    let (path, symbol) = (CString::new(path.as_str())?, CString::new(symbol.as_str())?);
    // The module stays loaded for the life of the process.
    let module = unsafe { dlopen(path.as_ptr(), RTLD_NOW) };
    let entry = if module.is_null() {
        module
    } else {
        unsafe { dlsym(module, symbol.as_ptr()) }
    };
    if entry.is_null() {
        return Err("cannot load the grammar entry point".into());
    }
    // SAFETY: the symbol is a generated Tree-sitter parser entry point.
    let entry: unsafe extern "C" fn() -> *const () = unsafe { std::mem::transmute(entry) };
    let language = unsafe { SyntaxLanguageFn::from_raw(entry) };
    let mut session = Session::headless(Size::new(20, 2), Theme::default())?;
    let mut output = io::stdout().lock();
    for line in io::stdin().lock().lines() {
        let line = line?;
        let reply = match line.strip_prefix("register ") {
            Some(name) => session
                .register_syntax_grammar(name, language.into())
                .map(|()| r#"{"status":0}"#.to_owned())
                .map_err(DocumentError::Runtime),
            None => document::execute(&mut session, &line).map(|reply| reply.to_string()),
        };
        let reply = reply.unwrap_or_else(|error| format!(r#"{{"status":{}}}"#, status(&error)));
        writeln!(output, "{reply}")?;
    }
    session.close()?;
    Ok(())
}
