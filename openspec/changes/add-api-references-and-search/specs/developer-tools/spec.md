## ADDED Requirements

### Requirement: Generated binding API references

The project website SHALL publish API references for Python, Go, C and C++ next to the Rust documentation, generated at build time from the same commit without downloads: Python signatures with type hints and docstrings, Go declarations and doc comments, and the C and C++ headers' functions, types, constants and capability bits with their comments. The API index and every reference page SHALL link each language.

#### Scenario: Read a Python method with its type hints

- GIVEN the website built from a checkout
- WHEN a reader opens the Python reference for `termite_tui`
- THEN `Session.poll` SHALL be listed with its signature `poll(timeout_ms: int = 0) -> Event` and its docstring
- AND a name in a docstring that refers to another documented item SHALL link to it

#### Scenario: Find a C capability bit and where it is explained

- GIVEN the website built from a checkout
- WHEN a reader opens the C reference for `termite.h`
- THEN the capability bits SHALL be one table with each macro's value
- AND each bit SHALL link to the guide section that introduces it
- AND the Python and Go capability constants SHALL link to the matching C row

#### Scenario: Build without Go

- GIVEN a machine without a Go toolchain
- WHEN the website is built
- THEN the build SHALL succeed with a warning that the Go reference is left out
- AND the Go index page SHALL say how to include it
- AND the site check SHALL fail on that build

### Requirement: Documented public binding API

CI SHALL fail when a public Python, Go, C or C++ API item that can carry a doc comment has none, and SHALL name each such item.

#### Scenario: An undocumented item fails the site check

- GIVEN a new public Go function without a doc comment
- WHEN the site check runs
- THEN it SHALL fail and name the function

### Requirement: Keyboard-accessible site search

Every website page SHALL offer a search over the pages, guide sections and API symbols of every language, from a static index built with the site, without a server or external scripts. The search box SHALL follow the WAI-ARIA combobox pattern with arrow keys, Enter, Escape and a key that focuses it from anywhere on the page.

#### Scenario: Open a C function from a guide with the keyboard

- GIVEN a guide page of the built website
- WHEN the reader presses `/`, types `termite_open`, presses Down and then Enter
- THEN the C reference SHALL open at the `termite_open` entry
- AND while choosing, the input's `aria-activedescendant` SHALL name the option whose `aria-selected` is true

#### Scenario: Search from a local copy

- GIVEN the built website opened from `file://` URLs
- WHEN the reader types `Session::poll` on the C++ reference page
- THEN the C++ method SHALL be the first result

### Requirement: Search results page

The website SHALL have a search page that lists every result for the query in its address and accepts a language filter.

#### Scenario: Filter the search page by language

- GIVEN the search page opened with the query `go: RunTest`
- WHEN the results are listed
- THEN every result SHALL be a Go symbol and the `tuitest` function `RunTest` SHALL be first
