# Design for Windows support

## Context

The runtime renders through Crossterm, which supports the Windows console, and
every Unix-specific path is already conditional: the SIGWINCH handler patch
that adds `SA_ONSTACK` for Go hosts, the Termina, Termion and Termwiz adapters,
scrolling regions (enabled only on Unix) and the owner-only permissions of the
inspector URL file. The work is to fill the remaining gaps, keep Unix behaviour
byte-identical, and prove Windows behaviour on hosted runners because the
maintainer has no Windows machine.

## Decisions

### Crossterm and the console, with virtual terminal processing required

Frames, hyperlinks, pointer shapes and text effects are written as VT
sequences, as on Unix. A live session on Windows calls Crossterm's
`supports_ansi`, which turns on `ENABLE_VIRTUAL_TERMINAL_PROCESSING`, and
fails with an I/O error when the console refuses it (consoles before Windows
10 1809). Raw mode, mouse capture and resize use Crossterm's console APIs:
resize arrives as a console buffer event, so no signal handler exists to patch
and the Go `SA_ONSTACK` fix is a no-op. Scrolling regions stay disabled on
Windows, as before, so `scroll_rows` reports that capability as absent.

### Key releases

The Windows console reports a release for every key, while Unix terminals
report releases only after key phases are enabled. Without this, a Windows key
would reach the application twice. On Windows the live poll drops releases
unless the session enabled key phases (Crossterm reports no keyboard
enhancement there, so the press-only fallback applies) and keeps waiting for
the rest of the timeout. The Unix poll is unchanged.

### Suspension without job control

`suspend_terminal` and `with_suspended_terminal` release and restore console
modes exactly as on Unix, which is what a host needs to run an editor or a
shell. Windows has no SIGTSTP or SIGCONT, and raw mode already delivers Ctrl+Z
as a key event on every platform, so nothing more is needed.

### Header clocks

`localtime_s` gives the local calendar time; the UTC offset is its difference
from the UTC instant, computed with a civil-date day count. The C runtime has
no zone abbreviation field, so a Windows clock shows the offset only.

### Library names and packaging

Cargo names the cdylib `termite_ffi.dll` with a `termite_ffi.dll.lib` import
library. The release zip keeps the DLL in `bin` and the import library in
`lib`, the usual Windows layout, with the same headers and documents as the
tar archives (which now also carry `termite_authoring.h`, needed by
`termite_authoring.hpp`). The wheel bundles the DLL and is tagged
`py3-none-win_amd64` by pip. The Python loader resolves a relative
`TERMITE_LIBRARY` path on Windows, where `LoadLibrary` would otherwise search
the DLL path rather than the working directory.

### Evidence on hosted runners

POSIX PTYs do not exist on Windows, so `tests/verify_windows_console.py` runs
programs in a pseudoconsole (ConPTY, through pywinpty) and reads the screen
through a terminal emulator (pyte), because the pseudoconsole re-renders and
repaints only changed cells. Events come from the `transport` example's
stderr. The script covers fullscreen, fixed and inline viewports, keys,
resize, the C, C++, Go and Python counters, and the two terminal probes that
check startup rollback and scoped suspension. Mouse delivery through a
pseudoconsole depends on the Windows build, so it is reported but not
required.

The C and C++ examples build with MSVC at `/W4 /WX` from the packaged header
layout. `examples/c/dashboard.c` now reads lines with `fgets`, because MSVC has
no `getline`. Fixture replay gains `--consumer` so the Windows job compares
C, C++, Go and Python replies with the native Rust ones.

### Line endings and symbolic links

`.gitattributes` checks text out with LF everywhere, because fixtures,
snapshots and `include_str!` sources compare bytes and the shell scripts run
under Git Bash; batch files use CRLF. The Windows jobs check symbolic links out
as links so the wheel carries the license texts, not their link targets.

## Risks

- Interactive behaviour that a pseudoconsole cannot show (Windows Terminal
  rendering, mouse in the console host, focus and paste events) is not
  exercised by CI.
- Lua on Windows is not built or tested.
- The DLL links the Visual C++ runtime dynamically, so C and C++ hosts need
  the Microsoft Visual C++ Redistributable (Python ships it).
