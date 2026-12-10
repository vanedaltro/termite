# Design: Python and Go cookbook starters

## One file per Python starter

`pipx run file.py` (pipx 1.4 or later) reads a PEP 723 `# /// script` block,
installs the listed dependencies into a cached environment and runs the
file. Each Python starter is therefore one file whose block names
`termite-tui>=0.5` (the first release with the asyncio application layer,
`run_test` and the widgets the starters use) and `requires-python = ">=3.9"`
(the package's floor). The wheel bundles the native library, so nothing else
is needed. The test sits next to the file and imports it as a module; the
app guards `run()` with `if __name__ == "__main__"`.

## One module per Go starter

`go run .` in a copied directory should work after `go get`, so each Go
starter is its own module with a `main` package rather than a package inside
`bindings/go` (which would tie a copy to the repository's module path). The
module requires `github.com/vanedaltro/termite/bindings/go v0.5.0`, the
release whose `ui` layer the starters use, and a `replace` directive points
it at `../../../bindings/go`. A local `replace` needs no `go.sum` entry and
no network, so CI builds the starters against the checkout. Users drop the
directive with `go mod edit -dropreplace` and fetch the tagged module and
the prebuilt library with the documented installer.

## Same apps, same behaviour

The Python and Go versions of each starter have the same widgets, ids, keys,
messages and status texts, and their tests follow the same script. A reader
can compare the two layers line by line, and one test plan covers both.
The starters use only documented layer features; where the runtime's legacy
Python radio set shows only its selected item, the form wizard uses a
`Select` for the plan in both languages.

## Deterministic tests without sleeps

The log viewer polls its source and the dashboard samples its metrics from
`set_interval`/`SetInterval` timers on the session clock. Headless pilots
keep that clock still unless the test advances it, so the tests write to a
temporary file or feed a scripted metrics source, advance one period at a
time and check the screen. One long advance runs an interval timer once,
so the tests step period by period. Pausing uses the timer's `pause` and
`resume`; a paused timer keeps its deadline, so resuming also calls `reset`
to avoid an immediate extra tick. No test sleeps.

## Verifier

`tests/verify_cookbook_bindings.py` is Python rather than shell so it runs
unchanged in the Windows job's bash and on Linux and macOS. It resolves the
library from `cargo metadata` (honouring `CARGO_TARGET_DIR`), runs each
Python test with the interpreter that runs the verifier (so the Windows job
covers Python 3.9 and 3.13), and sets cgo flags per platform: an rpath on
Unix, and on Windows `-L` plus the library directory on `PATH`, as the
existing Go Windows step does. It also enforces the layout (app, README,
test) so a new starter cannot land without a test.

## Alternatives considered

- A single Go module with three `cmd/` packages would share one `go.mod`,
  but a copied starter would then carry an unrelated module path.
- Testing the Python starters against the PyPI wheel would catch packaging
  problems but not regressions on `main`; the wheel check already covers
  packaging.
