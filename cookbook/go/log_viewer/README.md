# Log viewer (Go)

Follows a log file like `tail -f`, with a filter box and a minimum-level
drop-down. Without a file it shows a built-in demo stream. It is built on
the [`ui` component layer](../../../docs/go.md) and matches the
[Python log viewer](../../python/log_viewer/README.md) feature for feature.

```sh
go run . /var/log/system.log
go run .                      # the demo stream
```

| Key | Action |
| --- | --- |
| typing | filters lines (substring, case-insensitive) |
| Tab, then Enter and arrows | picks the minimum level in the drop-down |
| F2 | pauses or resumes following |
| F3 | clears the view |
| Ctrl+Q, Escape | quits |

## Start your own copy

The `replace` line in `go.mod` builds this starter against the bindings in
this checkout, which is how CI tests it. In a copy outside the repository,
delete that line and fetch the published module and the C library it links
(see [the installation guide](../../../docs/install.md#go-module-and-installer)):

```sh
go mod edit -dropreplace github.com/vanedaltro/termite/bindings/go
eval "$(go run github.com/vanedaltro/termite/bindings/go/cmd/termite-install@v0.5.0)"
go get github.com/vanedaltro/termite/bindings/go@v0.5.0
go run .
```

The installer prints the cgo settings (`CGO_CFLAGS`, `CGO_LDFLAGS`) for the
prebuilt library; `eval` applies them to the shell.

## How it works

- `FileSource.Read` returns the complete lines appended since the last
  read. It keeps an unfinished last line until its newline arrives and
  starts over when the file shrinks (truncation or rotation).
- `SetInterval(PollInterval, v.poll)` reads the source on the session clock,
  on the UI goroutine, so the app's state needs no locks and tests control
  time.
- New matching lines go to the `Log` widget with `WriteLines`, which
  appends without resubmitting the screen. A filter change clears the `Log`
  and writes the matching history again.
- F2 pauses the timer. `Resume` continues the period it had left (the time
  spent paused does not count), and the viewer reads the file at once to
  catch up.

`Source` is an interface: implement `Name` and `Read` to show another
stream. `Read` runs on the UI goroutine and must return quickly; a source
that blocks belongs in a worker (`App.RunWorker`) that posts lines back, as
the [Go guide](../../../docs/go.md#timers-workers-and-goroutines) describes.

## Test

`main_test.go` drives the app headless with
[`tuitest.RunTest`](../../../docs/go.md#testing): it appends to a temporary
file, advances the session clock, types a filter, picks a level with the
keyboard and checks the screen.

```sh
go test ./...
```

In a Termite checkout, CI runs it against the library built from source
(see [the cookbook guide](../../../docs/cookbook.md#python-and-go-starters)):

```sh
cargo build --locked -p termite-tui-ffi
python3 tests/verify_cookbook_bindings.py --go-only
```
