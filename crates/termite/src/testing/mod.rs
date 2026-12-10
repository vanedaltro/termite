//! Snapshot testing and a scripted input driver for headless sessions.
//!
//! [`assert_snapshot!`](crate::assert_snapshot) compares a session's current
//! frame with a stored snapshot file under `tests/snapshots/` in the calling
//! crate, and [`Pilot`] presses keys, types text, clicks nodes and advances the
//! clock of a headless session.
//!
//! ```
//! use termite::{Node, testing::{Pilot, Snapshots, UpdateMode}};
//!
//! # fn main() -> Result<(), termite::Error> {
//! let mut pilot = Pilot::new(20, 3)?;
//! pilot.submit(Node::label(1, "Hello"))?;
//! # let dir = std::env::temp_dir().join(format!("termite-doc-{}", std::process::id()));
//! let snapshots = Snapshots::new(&dir).update(UpdateMode::Always);
//! snapshots.assert(&mut pilot, "hello");
//! # std::fs::remove_dir_all(dir).ok();
//! # Ok(())
//! # }
//! ```
//!
//! A snapshot is the frame's [`snapshot_text`](crate::RenderedFrame::snapshot_text):
//! one line per row of symbols, one style letter per cell and a legend of the
//! letters' colors and attributes. Headless sessions use a fixed size, the
//! default theme unless the test sets another, and a virtual clock that starts
//! at the Unix epoch, so the same scene always produces the same bytes on every
//! machine and in every language binding.
//!
//! Set `TERMITE_UPDATE_SNAPSHOTS=1` to accept the current frames. See
//! [`UpdateMode`] for the other values.

mod diff;
mod format;
mod pilot;
#[cfg(not(target_arch = "wasm32"))]
mod terminal_bytes;

use std::{
    fmt, fs, io,
    path::{Path, PathBuf},
};

pub use diff::{SnapshotComparison, compare_snapshots, snapshot_report};
pub use pilot::Pilot;
#[cfg(not(target_arch = "wasm32"))]
pub use terminal_bytes::{terminal_update, without_blink};

use crate::{Error, RenderedFrame, Session};

/// The environment variable that selects the [`UpdateMode`].
pub const UPDATE_ENV: &str = "TERMITE_UPDATE_SNAPSHOTS";

/// When snapshot files are written instead of compared.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateMode {
    /// Compare only: a missing or different snapshot fails.
    Never,
    /// Write missing snapshots and pass; a different snapshot fails.
    New,
    /// Write every snapshot that is missing or different, and pass.
    Always,
}

impl UpdateMode {
    /// Read the mode from `TERMITE_UPDATE_SNAPSHOTS` and `CI`.
    pub fn from_env() -> Self {
        Self::from_values(
            std::env::var(UPDATE_ENV).ok().as_deref(),
            std::env::var("CI").ok().as_deref(),
        )
    }

    /// Resolve the mode from the values of `TERMITE_UPDATE_SNAPSHOTS` and `CI`.
    ///
    /// `1`, `true`, `yes` and `always` select [`Always`](Self::Always); `new`
    /// selects [`New`](Self::New); `0`, `false`, `no` and `never` select
    /// [`Never`](Self::Never). Unset, empty or `auto` selects `New`, or `Never`
    /// when `CI` is set to anything other than empty, `0` or `false`, so a
    /// continuous integration run never records a snapshot nobody reviewed.
    pub fn from_values(update: Option<&str>, ci: Option<&str>) -> Self {
        let update = update.map(|value| value.trim().to_ascii_lowercase());
        match update.as_deref() {
            Some("1" | "true" | "yes" | "always") => Self::Always,
            Some("new") => Self::New,
            Some("0" | "false" | "no" | "never") => Self::Never,
            _ => {
                let ci = ci.map(|value| value.trim().to_ascii_lowercase());
                if matches!(ci.as_deref(), None | Some("" | "0" | "false")) {
                    Self::New
                } else {
                    Self::Never
                }
            }
        }
    }
}

/// Something that can produce the frame to snapshot.
pub trait SnapshotSource {
    /// Paint, if needed, and return the current frame.
    fn snapshot_frame(&mut self) -> Result<RenderedFrame, Error>;
}

impl SnapshotSource for Session {
    fn snapshot_frame(&mut self) -> Result<RenderedFrame, Error> {
        self.inspect_frame().cloned()
    }
}

impl SnapshotSource for RenderedFrame {
    fn snapshot_frame(&mut self) -> Result<RenderedFrame, Error> {
        Ok(self.clone())
    }
}

impl<T: SnapshotSource + ?Sized> SnapshotSource for &mut T {
    fn snapshot_frame(&mut self) -> Result<RenderedFrame, Error> {
        (**self).snapshot_frame()
    }
}

/// What a passing snapshot check did.
///
/// New variants may be added in a minor release, so a `match` needs a
/// wildcard arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum SnapshotOutcome {
    /// The stored snapshot matched.
    Matched,
    /// No snapshot was stored, so the current frame was written.
    Created,
    /// The stored snapshot differed and was replaced.
    Updated,
}

/// A snapshot that differs from the current frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotMismatch {
    /// The snapshot's name.
    pub name: String,
    /// The stored snapshot.
    pub path: PathBuf,
    /// The current frame, written next to the stored snapshot for review.
    pub new_path: PathBuf,
    /// The side-by-side HTML report.
    pub report_path: PathBuf,
    /// Cells whose symbol or style differs.
    pub differing_cells: usize,
    /// The readable text diff.
    pub diff: String,
}

/// Why a snapshot check failed.
///
/// New variants may be added in a minor release, so a `match` needs a
/// wildcard arm.
#[derive(Debug)]
#[non_exhaustive]
pub enum SnapshotError {
    /// The stored snapshot differs from the current frame.
    Mismatch(Box<SnapshotMismatch>),
    /// No snapshot is stored and the update mode does not allow writing one.
    Missing {
        /// The snapshot's name.
        name: String,
        /// Where the snapshot is expected.
        path: PathBuf,
        /// Where the current frame was written for review.
        new_path: PathBuf,
    },
    /// The name is empty or contains characters other than ASCII letters,
    /// digits, `-`, `_` and `.`.
    InvalidName(String),
    /// The session could not paint.
    Session(Error),
    /// A snapshot file could not be read or written.
    Io {
        /// The file.
        path: PathBuf,
        /// The I/O error.
        error: io::Error,
    },
}

impl fmt::Display for SnapshotError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Mismatch(mismatch) => {
                writeln!(
                    f,
                    "snapshot `{}` does not match {}",
                    mismatch.name,
                    mismatch.path.display()
                )?;
                f.write_str(&mismatch.diff)?;
                writeln!(f, "actual frame: {}", mismatch.new_path.display())?;
                writeln!(f, "side-by-side report: {}", mismatch.report_path.display())?;
                write!(f, "run with {UPDATE_ENV}=1 to accept the new frame")
            }
            Self::Missing {
                name,
                path,
                new_path,
            } => write!(
                f,
                "snapshot `{name}` is missing: {}\nactual frame: {}\nrun with {UPDATE_ENV}=1 to record it",
                path.display(),
                new_path.display()
            ),
            Self::InvalidName(name) => write!(
                f,
                "snapshot name `{name}` must be non-empty ASCII letters, digits, `-`, `_` or `.`"
            ),
            Self::Session(error) => write!(f, "the session could not paint: {error}"),
            Self::Io { path, error } => write!(f, "{}: {error}", path.display()),
        }
    }
}

impl std::error::Error for SnapshotError {}

/// A snapshot directory and how to compare and update the files in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshots {
    dir: PathBuf,
    svg: bool,
    update: Option<UpdateMode>,
}

impl Snapshots {
    /// Store snapshots in `dir`, creating it when the first snapshot is written.
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self {
            dir: dir.into(),
            svg: false,
            update: None,
        }
    }

    /// Also store and compare an SVG rendering as `NAME.svg`.
    pub fn svg(mut self, enabled: bool) -> Self {
        self.svg = enabled;
        self
    }

    /// Use this mode instead of reading it from the environment.
    pub fn update(mut self, mode: UpdateMode) -> Self {
        self.update = Some(mode);
        self
    }

    /// The directory snapshots are stored in.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// The stored snapshot file for `name`.
    pub fn path(&self, name: &str) -> PathBuf {
        self.dir.join(format!("{name}.snap"))
    }

    /// Compare the source's current frame with the snapshot `name`.
    ///
    /// On a mismatch the current frame is written to `NAME.snap.new` and a
    /// side-by-side report to `NAME.diff.html` next to the snapshot. A passing
    /// check removes both.
    pub fn check<S: SnapshotSource + ?Sized>(
        &self,
        source: &mut S,
        name: &str,
    ) -> Result<SnapshotOutcome, SnapshotError> {
        if name.is_empty()
            || name.starts_with('.')
            || !name
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.'))
        {
            return Err(SnapshotError::InvalidName(name.into()));
        }
        let frame = source.snapshot_frame().map_err(SnapshotError::Session)?;
        let mut artifacts = vec![(format!("{name}.snap"), frame.snapshot_text())];
        if self.svg {
            artifacts.push((format!("{name}.svg"), frame.snapshot_svg()));
        }
        let mode = self.update.unwrap_or_else(UpdateMode::from_env);
        let mut outcome = SnapshotOutcome::Matched;
        let mut failure = None;
        for (file, actual) in &artifacts {
            let path = self.dir.join(file);
            let new_path = self.dir.join(format!("{file}.new"));
            let stored = match fs::read(&path) {
                Ok(bytes) => Some(bytes),
                Err(error) if error.kind() == io::ErrorKind::NotFound => None,
                Err(error) => return Err(SnapshotError::Io { path, error }),
            };
            match stored {
                Some(bytes) if bytes == actual.as_bytes() => {
                    remove_stale(&new_path)?;
                }
                None if mode != UpdateMode::Never => {
                    write(&path, actual)?;
                    remove_stale(&new_path)?;
                    outcome = SnapshotOutcome::Created;
                }
                Some(_) if mode == UpdateMode::Always => {
                    write(&path, actual)?;
                    remove_stale(&new_path)?;
                    if outcome == SnapshotOutcome::Matched {
                        outcome = SnapshotOutcome::Updated;
                    }
                }
                None => {
                    write(&new_path, actual)?;
                    failure.get_or_insert(SnapshotError::Missing {
                        name: name.into(),
                        path,
                        new_path,
                    });
                }
                Some(bytes) => {
                    write(&new_path, actual)?;
                    let expected = String::from_utf8_lossy(&bytes);
                    let (differing_cells, diff) = if file.ends_with(".snap") {
                        let comparison = compare_snapshots(&expected, actual);
                        (comparison.differing_cells, comparison.diff)
                    } else {
                        (0, "the SVG rendering differs\n".into())
                    };
                    if !matches!(failure, Some(SnapshotError::Mismatch(_))) {
                        failure = Some(SnapshotError::Mismatch(Box::new(SnapshotMismatch {
                            name: name.into(),
                            path,
                            new_path,
                            report_path: self.dir.join(format!("{name}.diff.html")),
                            differing_cells,
                            diff,
                        })));
                    }
                }
            }
        }
        let report = self.dir.join(format!("{name}.diff.html"));
        let Some(failure) = failure else {
            remove_stale(&report)?;
            return Ok(outcome);
        };
        if matches!(failure, SnapshotError::Mismatch(_)) {
            let expected = fs::read(self.path(name))
                .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
                .unwrap_or_default();
            write(&report, &snapshot_report(name, &expected, &artifacts[0].1))?;
        } else {
            remove_stale(&report)?;
        }
        Err(failure)
    }

    /// Like [`check`](Self::check), but panic with the readable diff on failure.
    #[track_caller]
    pub fn assert<S: SnapshotSource + ?Sized>(&self, source: &mut S, name: &str) {
        if let Err(error) = self.check(source, name) {
            panic!("{error}");
        }
    }
}

fn write(path: &Path, contents: &str) -> Result<(), SnapshotError> {
    let io = |error| SnapshotError::Io {
        path: path.to_owned(),
        error,
    };
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(io)?;
    }
    fs::write(path, contents).map_err(io)
}

fn remove_stale(path: &Path) -> Result<(), SnapshotError> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(SnapshotError::Io {
            path: path.to_owned(),
            error,
        }),
        _ => Ok(()),
    }
}

/// Compare a session's current frame with `tests/snapshots/NAME.snap` in the
/// calling crate, and panic with a readable cell diff when they differ.
///
/// The first argument is a [`Session`](crate::Session), a
/// [`Pilot`](crate::testing::Pilot), a [`RenderedFrame`](crate::RenderedFrame) or a mutable
/// reference to one. See [`Snapshots`](crate::testing::Snapshots) for another
/// directory, SVG companions or an explicit update mode.
///
/// ```no_run
/// # fn main() -> Result<(), termite::Error> {
/// let mut session = termite::Session::headless(termite::Size::new(20, 2), termite::Theme::default())?;
/// session.submit(termite::Node::label(1, "Hello"))?;
/// termite::assert_snapshot!(session, "hello");
/// # Ok(())
/// # }
/// ```
#[macro_export]
macro_rules! assert_snapshot {
    ($source:expr, $name:expr $(,)?) => {
        $crate::testing::Snapshots::new(
            ::std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests")
                .join("snapshots"),
        )
        .assert(&mut $source, $name)
    };
}
