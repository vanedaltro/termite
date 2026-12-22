# Security policy

## Supported versions

Security fixes land on `main` for the next release and are released as a
patch for the latest 1.x minor release line, from its maintenance branch.

| Version | Supported | Notes |
| --- | --- | --- |
| `main` | Yes | Fixes land here first. |
| 1.0.x | Yes | Latest release line; patches come from a `release/1.0` branch, created from `v1.0.0` when the first patch is needed. |
| 0.7.x and older, and the 1.0.0 release candidates | No | Upgrade to 1.0.x. |

When a new minor version is released, the previous line stops receiving
fixes: 1.x minor releases are backward compatible, so upgrading to the
latest one needs no code changes. The [stability policy](docs/stability.md#release-process) describes
the branches and the release process.

## Reporting a vulnerability

Please report security issues privately through GitHub's
[private vulnerability reporting](https://github.com/vanedaltro/termite/security/advisories/new)
(the repository's **Security** tab, then **Report a vulnerability**), not in
a public issue, discussion or pull request. Only the maintainers can see the
report. Include:

- the affected version or commit;
- the language binding (Rust, C, C++, Python, Go or Lua) and the transport
  or backend involved;
- the operating system and terminal emulator, if relevant;
- steps to reproduce, ideally a minimal program or scene document;
- what an attacker gains, as far as you know.

## What to expect

- **Acknowledgement** within 7 days of the report.
- **An initial assessment** (whether we consider it a vulnerability, and how
  severe) within 14 days.
- **Updates** in the private advisory as the fix progresses.
- **A fix** in a patch release for every supported line, normally within 90
  days of the report, sooner for severe issues. We agree the disclosure date
  with you.
- **An advisory** published on GitHub once the fix is released, with a CVE
  when one applies and credit to the reporter unless you prefer otherwise.

Please give us a chance to release a fix before you disclose the issue
publicly.

## Vulnerabilities in dependencies

- `cargo deny check` runs in CI on every push and pull request, with
  `deny.toml`. It fails on RustSec security advisories, unmaintained crates,
  yanked versions and disallowed licenses, across every Cargo feature. Run it
  locally with `just audit`.
- Dependabot opens weekly pull requests for Cargo and GitHub Actions
  updates, and CI (including `cargo deny`) checks each one.
- Rust users pick up a fixed dependency with `cargo update`, because the
  published crates do not pin exact versions. The prebuilt C library
  archives and Python wheels bundle their dependencies, so when an advisory
  affects code they ship, we publish a patch release with rebuilt
  artifacts. 0.4.1 was such a release: it updated `serde_json` for
  RUSTSEC-2026-0649, RUSTSEC-2026-0650 and RUSTSEC-2026-0659, from the
  `release/0.4` branch.
- An advisory that does not affect Termite (for example, in code only used
  by a test or an unused feature) is added to the `ignore` list in
  `deny.toml` with a comment giving the reason, never silenced without one.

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
