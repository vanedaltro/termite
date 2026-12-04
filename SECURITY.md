# Security policy

## Reporting a vulnerability

Please report security issues privately through GitHub's
[private vulnerability reporting](https://github.com/vanedaltro/termite/security/advisories/new)
rather than in a public issue. Include the affected version or commit, the
binding or transport involved, and steps to reproduce.

You should get a first response within a week. Once a fix is ready, it is
released and the advisory is published with credit to the reporter unless
you prefer otherwise.

## Supported versions

Termite is pre-1.0. Security fixes go into the latest release only.

## Scope

Areas where a defect is most likely to matter:

- the C ABI in `crates/termite-ffi` (buffer lengths, ownership and UTF-8
  handling across the boundary);
- the JSON scene protocol parser in `crates/termite/src/document.rs`;
- the browser transport, which serves a session over a local HTTP port;
- the opt-in live inspector (`devtools`), which serves a token-protected
  inspector page and API on a loopback HTTP port (see
  [its security notes](docs/devtools.md#security));
- terminal escape sequences written from application-provided text.

Grammars registered through the optional `syntax` feature run native parser
code inside the host process. They are trusted by design and must come from
the application, never from end users.
