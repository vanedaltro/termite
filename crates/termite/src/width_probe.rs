//! The terminal width probe: write each uncertain cluster class on a scratch
//! row and read back where the cursor ended up.
//!
//! Everything goes out in one write and the replies are read with one
//! deadline, so a remote terminal costs a single round trip:
//!
//! 1. DECRQM for DEC mode 2027 (grapheme cluster widths), then `CSI ? 2027 h`
//!    and DECRQM again, so the measurements below run with the mode on when
//!    the terminal supports it.
//! 2. For each class: CUP to column 1 of the scratch row, the class's probe
//!    cluster, DSR 6 (cursor position report). The width is the reported
//!    column minus one.
//! 3. XTVERSION (`CSI > 0 q`) for the terminal's identity.
//! 4. Erase the scratch row, restore the cursor, and DSR 5 as an end marker:
//!    every terminal answers it, so the probe stops waiting as soon as the
//!    replies are in, even when the terminal ignores the other queries.
//!
//! Missing, malformed or late replies leave classes on the fallback.

use std::{
    io::{self, Write},
    time::{Duration, Instant},
};

use crate::{
    text::ClusterClass,
    text_width::{Mode2027, ProbeReport},
};

/// The classes the probe measures, in request order.
pub(crate) const PROBED: [ClusterClass; 12] = ClusterClass::UNCERTAIN;

/// The probe's write for a 1-based scratch row.
pub(crate) fn request(row: u16) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(512);
    // Save the cursor, then mode 2027: query, enable, query.
    bytes.extend_from_slice(b"\x1b7\x1b[?2027$p\x1b[?2027h\x1b[?2027$p");
    for class in PROBED {
        write!(bytes, "\x1b[{row};1H{}\x1b[6n", class.probe_cluster()).expect("Vec write");
    }
    write!(bytes, "\x1b[>0q\x1b[{row};1H\x1b[2K\x1b8\x1b[5n").expect("Vec write");
    bytes
}

/// One reply recognised in the input stream.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Reply {
    /// `CSI row ; column R`.
    Position(u16),
    /// `CSI ? 2027 ; value $ y`.
    Mode(u16),
    /// `DCS > | text ST`.
    Version(String),
    /// `CSI 0 n` (the end marker).
    Status,
}

/// Incremental reply parser. Bytes that are not part of a recognised reply
/// (key presses typed during the probe, unrelated reports) are skipped.
#[derive(Debug, Default)]
pub(crate) struct Replies {
    buffer: Vec<u8>,
    positions: Vec<u16>,
    modes: Vec<u16>,
    version: Option<String>,
    finished: bool,
}

impl Replies {
    /// Add input bytes; returns true once the end marker arrived.
    pub(crate) fn feed(&mut self, bytes: &[u8]) -> bool {
        self.buffer.extend_from_slice(bytes);
        let mut start = 0;
        while let Some(offset) = self.buffer[start..].iter().position(|&byte| byte == 0x1b) {
            let at = start + offset;
            match parse(&self.buffer[at..]) {
                Parsed::Reply(reply, length) => {
                    match reply {
                        Reply::Position(column) => self.positions.push(column),
                        Reply::Mode(value) => self.modes.push(value),
                        Reply::Version(text) => self.version = Some(text),
                        Reply::Status => self.finished = true,
                    }
                    start = at + length;
                }
                Parsed::Skip(length) => start = at + length,
                Parsed::Incomplete => {
                    start = at;
                    break;
                }
            }
            if self.finished {
                break;
            }
        }
        if !self.finished {
            // Keep only a possibly incomplete escape sequence.
            let keep = self.buffer[start..]
                .iter()
                .position(|&byte| byte == 0x1b)
                .map_or(self.buffer.len(), |offset| start + offset);
            self.buffer.drain(..keep);
            // A runaway sequence cannot grow the buffer without bound.
            if self.buffer.len() > 4096 {
                self.buffer.clear();
            }
        }
        self.finished
    }

    /// The report for what arrived, plus the XTVERSION text.
    pub(crate) fn report(self, timed_out: bool) -> (ProbeReport, Option<String>) {
        let mut report = ProbeReport {
            ran: true,
            timed_out,
            ..ProbeReport::default()
        };
        for (index, class) in PROBED.into_iter().enumerate() {
            match self.positions.get(index) {
                Some(&column) if column >= 1 => report.widths.push((class, column - 1)),
                _ => report.missing.push(class),
            }
        }
        if let Some(&before) = self.modes.first() {
            report.mode_2027_before = Mode2027::from_decrpm(before);
        }
        if let Some(&after) = self.modes.get(1) {
            report.mode_2027 = Mode2027::from_decrpm(after);
        }
        report.mode_2027_enabled =
            report.mode_2027 == Mode2027::Set && report.mode_2027_before == Mode2027::Reset;
        (report, self.version)
    }
}

enum Parsed {
    Reply(Reply, usize),
    /// An escape sequence that is not a probe reply (or garbage) of this length.
    Skip(usize),
    Incomplete,
}

/// Parse one escape sequence at the start of `bytes` (which starts with ESC).
fn parse(bytes: &[u8]) -> Parsed {
    let Some(&kind) = bytes.get(1) else {
        return Parsed::Incomplete;
    };
    match kind {
        b'[' => parse_csi(bytes),
        b'P' => parse_dcs(bytes),
        _ => Parsed::Skip(1),
    }
}

fn parse_csi(bytes: &[u8]) -> Parsed {
    // Parameters and intermediates, then a final byte in 0x40..=0x7E.
    let Some(end) = bytes[2..]
        .iter()
        .position(|byte| (0x40..=0x7e).contains(byte))
        .map(|offset| offset + 2)
    else {
        return if bytes[2..].iter().all(|byte| (0x20..=0x3f).contains(byte)) {
            Parsed::Incomplete
        } else {
            Parsed::Skip(1)
        };
    };
    if bytes[2..end]
        .iter()
        .any(|byte| !(0x20..=0x3f).contains(byte))
    {
        return Parsed::Skip(1);
    }
    let body = &bytes[2..end];
    let length = end + 1;
    let numbers = |text: &[u8]| -> Option<Vec<u16>> {
        std::str::from_utf8(text)
            .ok()?
            .split(';')
            .map(|part| part.parse().ok())
            .collect()
    };
    let reply = match bytes[end] {
        b'R' => numbers(body).and_then(|values| match values[..] {
            [_, column] => Some(Reply::Position(column)),
            _ => None,
        }),
        b'y' => body
            .strip_prefix(b"?")
            .and_then(|body| body.strip_suffix(b"$"))
            .and_then(numbers)
            .and_then(|values| match values[..] {
                [2027, value] => Some(Reply::Mode(value)),
                _ => None,
            }),
        b'n' if body == b"0" => Some(Reply::Status),
        _ => None,
    };
    match reply {
        Some(reply) => Parsed::Reply(reply, length),
        None => Parsed::Skip(length),
    }
}

fn parse_dcs(bytes: &[u8]) -> Parsed {
    let Some(end) = bytes.windows(2).position(|pair| pair == b"\x1b\\") else {
        return if bytes.len() > 512 {
            Parsed::Skip(1)
        } else {
            Parsed::Incomplete
        };
    };
    let length = end + 2;
    match bytes[2..end].strip_prefix(b">|") {
        Some(text) => Parsed::Reply(
            Reply::Version(String::from_utf8_lossy(text).trim().to_owned()),
            length,
        ),
        None => Parsed::Skip(length),
    }
}

/// Write the probe to `output` and read replies from `input` until the end
/// marker or the deadline.
#[cfg(unix)]
pub(crate) fn run(
    output: &mut impl Write,
    input: std::os::fd::RawFd,
    row: u16,
    timeout: Duration,
) -> io::Result<(ProbeReport, Option<String>)> {
    output.write_all(&request(row))?;
    output.flush()?;
    let deadline = Instant::now() + timeout;
    let mut replies = Replies::default();
    let mut buffer = [0u8; 1024];
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Ok(replies.report(true));
        }
        // poll counts whole milliseconds and may wake early, so a quiet
        // poll only loops back to the deadline check above.
        if !readable(input, remaining)? {
            continue;
        }
        // SAFETY: the buffer is valid for its length; `input` is an open descriptor.
        let read = unsafe { libc::read(input, buffer.as_mut_ptr().cast(), buffer.len()) };
        if read < 0 {
            let error = io::Error::last_os_error();
            if error.kind() == io::ErrorKind::Interrupted {
                continue;
            }
            return Err(error);
        }
        if read == 0 {
            return Ok(replies.report(true));
        }
        if replies.feed(&buffer[..read as usize]) {
            return Ok(replies.report(false));
        }
    }
}

#[cfg(unix)]
fn readable(input: std::os::fd::RawFd, timeout: Duration) -> io::Result<bool> {
    let mut descriptor = libc::pollfd {
        fd: input,
        events: libc::POLLIN,
        revents: 0,
    };
    // Round up, so a wait never ends before the requested time.
    let millis = libc::c_int::try_from(timeout.as_micros().div_ceil(1000).max(1))
        .unwrap_or(libc::c_int::MAX);
    loop {
        // SAFETY: one valid pollfd for the duration of the call.
        let ready = unsafe { libc::poll(&mut descriptor, 1, millis) };
        if ready >= 0 {
            return Ok(ready > 0);
        }
        let error = io::Error::last_os_error();
        if error.kind() != io::ErrorKind::Interrupted {
            return Err(error);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn widths(report: &ProbeReport) -> Vec<(&'static str, u16)> {
        report
            .widths
            .iter()
            .map(|(class, width)| (class.name(), *width))
            .collect()
    }

    #[test]
    fn the_request_measures_every_class_on_the_scratch_row() {
        let request = String::from_utf8(request(7)).unwrap();
        assert!(request.starts_with("\x1b7\x1b[?2027$p\x1b[?2027h\x1b[?2027$p"));
        assert_eq!(request.matches("\x1b[6n").count(), PROBED.len());
        assert_eq!(request.matches("\x1b[7;1H").count(), PROBED.len() + 1);
        for class in PROBED {
            assert!(request.contains(&format!("\x1b[7;1H{}\x1b[6n", class.probe_cluster())));
        }
        assert!(request.ends_with("\x1b[>0q\x1b[7;1H\x1b[2K\x1b8\x1b[5n"));
    }

    #[test]
    fn replies_split_anywhere_with_noise_are_parsed() {
        let mut stream = Vec::new();
        stream.extend_from_slice(b"\x1b[?2027;2$y\x1b[?2027;1$y");
        for (index, _) in PROBED.iter().enumerate() {
            write!(stream, "\x1b[3;{}R", 2 + index % 3).unwrap();
            if index == 4 {
                // A key press and an unrelated report typed during the probe.
                stream.extend_from_slice(b"x\x1b[I\x1bOA");
            }
        }
        stream.extend_from_slice(b"\x1bP>|kitty(0.40.1)\x1b\\\x1b[0n");
        for chunk in [1, 2, 3, 7, stream.len()] {
            let mut replies = Replies::default();
            let mut finished = false;
            for piece in stream.chunks(chunk) {
                finished = replies.feed(piece);
                if finished {
                    break;
                }
            }
            assert!(finished, "chunk {chunk}");
            let (report, version) = replies.report(false);
            assert_eq!(version.as_deref(), Some("kitty(0.40.1)"));
            assert_eq!(report.mode_2027_before, Mode2027::Reset);
            assert_eq!(report.mode_2027, Mode2027::Set);
            assert!(report.mode_2027_enabled);
            assert!(report.missing.is_empty());
            assert_eq!(widths(&report)[0], ("emoji_vs16", 1));
            assert_eq!(widths(&report)[1], ("emoji_vs15", 2));
            assert_eq!(widths(&report)[2], ("emoji_zwj", 3));
        }
    }

    #[test]
    fn missing_and_garbage_replies_leave_classes_unmeasured() {
        let mut replies = Replies::default();
        assert!(!replies.feed(b"\x1b[3;3R\x1b[3;xR\x1b[?2027;0$y\x1b[?2027;0$y\xff\xfe"));
        assert!(!replies.feed(&[b'z'; 5000]));
        let (report, version) = replies.report(true);
        assert!(report.timed_out && report.ran);
        assert_eq!(version, None);
        assert_eq!(widths(&report), [("emoji_vs16", 2)]);
        assert_eq!(report.missing.len(), PROBED.len() - 1);
        assert_eq!(report.mode_2027, Mode2027::NotRecognized);
        assert!(!report.mode_2027_enabled);
    }
}

/// The probe against a real pseudo-terminal: a thread plays the terminal on
/// the master side, reading the probe and writing scripted replies.
#[cfg(all(test, unix))]
mod pty_tests {
    use std::{
        fs::File,
        io::{Read, Write},
        os::fd::{AsRawFd, FromRawFd, OwnedFd},
        thread,
        time::{Duration, Instant},
    };

    use super::*;

    /// A raw-mode pseudo-terminal: (master, slave).
    fn pty() -> (File, File) {
        let mut master = -1;
        let mut slave = -1;
        // SAFETY: openpty writes two descriptors; the null pointers request defaults.
        let status = unsafe {
            libc::openpty(
                &mut master,
                &mut slave,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        assert_eq!(status, 0, "openpty: {}", io::Error::last_os_error());
        // SAFETY: both descriptors were just opened and are owned here.
        let (master, slave) =
            unsafe { (OwnedFd::from_raw_fd(master), OwnedFd::from_raw_fd(slave)) };
        // SAFETY: a zeroed termios is filled by tcgetattr before use.
        unsafe {
            let mut attributes: libc::termios = std::mem::zeroed();
            assert_eq!(libc::tcgetattr(slave.as_raw_fd(), &mut attributes), 0);
            libc::cfmakeraw(&mut attributes);
            assert_eq!(
                libc::tcsetattr(slave.as_raw_fd(), libc::TCSANOW, &attributes),
                0
            );
        }
        (File::from(master), File::from(slave))
    }

    /// Read from the master until `marker` arrives (or 10 s pass).
    fn read_until(master: &mut File, marker: &[u8]) -> Vec<u8> {
        let deadline = Instant::now() + Duration::from_secs(10);
        let mut received = Vec::new();
        let mut buffer = [0u8; 1024];
        while !received
            .windows(marker.len())
            .any(|window| window == marker)
        {
            assert!(Instant::now() < deadline, "no {marker:?} in {received:?}");
            let read = master.read(&mut buffer).unwrap();
            received.extend_from_slice(&buffer[..read]);
        }
        received
    }

    fn probe_with_terminal(
        timeout: Duration,
        terminal: impl FnOnce(&mut File, Vec<u8>) + Send + 'static,
    ) -> (ProbeReport, Option<String>, Duration) {
        let (mut master, mut slave) = pty();
        let input = slave.as_raw_fd();
        let player = thread::spawn(move || {
            let request = read_until(&mut master, b"\x1b[5n");
            terminal(&mut master, request);
            master
        });
        let started = Instant::now();
        let (report, version) = run(&mut slave, input, 4, timeout).unwrap();
        let elapsed = started.elapsed();
        drop(player.join().unwrap());
        (report, version, elapsed)
    }

    #[test]
    fn scripted_replies_become_class_widths() {
        let (report, version, _) =
            probe_with_terminal(Duration::from_secs(10), |master, request| {
                // The probe was written to the scratch row, one cluster per class.
                let request = String::from_utf8(request).unwrap();
                assert!(request.contains("\x1b[4;1H\u{2764}\u{fe0f}\x1b[6n"));
                let mut replies = b"\x1b[?2027;0$y\x1b[?2027;0$y".to_vec();
                for (index, _) in PROBED.iter().enumerate() {
                    // emoji_vs16 one cell, everything else two.
                    write!(replies, "\x1b[4;{}R", if index == 0 { 2 } else { 3 }).unwrap();
                }
                replies.extend_from_slice(b"\x1bP>|XTerm(390)\x1b\\\x1b[0n");
                master.write_all(&replies).unwrap();
            });
        assert!(report.ran && !report.timed_out);
        assert_eq!(version.as_deref(), Some("XTerm(390)"));
        assert_eq!(report.widths.len(), PROBED.len());
        assert_eq!(report.widths[0], (ClusterClass::EmojiVs16, 1));
        assert!(report.widths[1..].iter().all(|&(_, width)| width == 2));
        assert_eq!(report.mode_2027, Mode2027::NotRecognized);
        assert!(!report.mode_2027_enabled);
    }

    #[test]
    fn a_silent_terminal_times_out_once() {
        let timeout = Duration::from_millis(200);
        let (report, version, elapsed) = probe_with_terminal(timeout, |_, _| {});
        assert!(report.ran && report.timed_out);
        assert_eq!(version, None);
        assert!(report.widths.is_empty());
        assert_eq!(report.missing.len(), PROBED.len());
        // One deadline for all classes, not one per class.
        assert!(elapsed >= timeout, "{elapsed:?}");
        assert!(elapsed < timeout * 10, "{elapsed:?}");
    }

    #[test]
    fn garbage_and_partial_replies_keep_what_parsed() {
        let (report, _, _) = probe_with_terminal(Duration::from_secs(10), |master, _| {
            master
                .write_all(b"\xff\x1b[4;3R\x1b[?2027;2$y\x1b[?2027;1$yjunk\x1b[4;;R\x1b[4;5")
                .unwrap();
            master.write_all(b"R\x1b[0n").unwrap();
        });
        assert!(!report.timed_out);
        // The empty-column reply is skipped, so the second class gets column 5.
        assert_eq!(
            report.widths,
            [(ClusterClass::EmojiVs16, 2), (ClusterClass::EmojiVs15, 4)]
        );
        assert_eq!(report.missing.len(), PROBED.len() - 2);
        assert!(report.mode_2027_enabled);
    }
}
