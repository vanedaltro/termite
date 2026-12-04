## ADDED Requirements

### Requirement: Windows console hosts
Termite SHALL run live and headless sessions on Windows 10 and 11 (x86_64, MSVC toolchain) through the Crossterm backend in Windows Terminal and the console host, with fullscreen, fixed and inline viewports, raw mode, key input, mouse capture and resize reported by the console.

#### Scenario: Draw, read keys and resize in a pseudoconsole
- GIVEN a live fullscreen, fixed or inline session in a Windows pseudoconsole
- WHEN the console delivers a key and then a resize, and the user presses Escape
- THEN the session SHALL draw the view, report the key once, report the resized dimensions and quit with a successful exit status

#### Scenario: Equivalent replies on Windows
- GIVEN the shared replay fixtures and the Rust, C, C++, Go and Python dashboard consumers built on Windows
- WHEN each consumer replays every fixture
- THEN every consumer SHALL match the fixture expectations and the native Rust replies

### Requirement: Windows console modes
A live session on Windows SHALL require virtual terminal processing and SHALL return an error before changing console modes when the console cannot enable it. Terminal suspension SHALL release and restore console modes for a host operation without job control. Header clocks SHALL show the local UTC offset.

#### Scenario: Restore console modes after a failed startup or a suspension
- GIVEN a live session in a Windows pseudoconsole
- WHEN startup fails after raw mode was enabled, or a host operation panics while the terminal is suspended
- THEN raw mode SHALL be restored and terminal ownership released or resumed as on Unix

#### Scenario: Show the local offset in a header clock
- GIVEN a live session on Windows
- WHEN it samples the host wall time
- THEN the time SHALL carry the local UTC offset reported by the C runtime and no zone abbreviation
