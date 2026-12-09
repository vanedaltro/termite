# Form wizard (Go)

A three-step sign-up form: account details, a plan, and a review page. Each
step is validated before the next one opens, and submitting prints the
answers as JSON. It is built on the [`ui` component layer](../../../docs/go.md)
and matches the [Python form wizard](../../python/form_wizard/README.md).

```sh
go run .
go run . > answers.json   # the JSON goes to standard output
```

| Key | Action |
| --- | --- |
| Tab | moves between fields and buttons |
| Enter in a field | moves to the next field, or validates the step |
| Enter on a button, a click | presses it |
| Ctrl+N, Ctrl+B | next and previous step |
| Escape | cancels (nothing is printed) |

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

- `Compose` builds every step at once, each a `Vertical` with an id.
  `ShowStep` hides the others with `SetDisplay(false)`, which keeps their
  widgets and values, so going back shows what was typed.
- `problems(step)` returns the field to focus and a message for each
  problem. `Next` shows the messages in one line and focuses the first
  field to fix.
- The seats field is an `Input` with `Type = "integer"` and `MaxLength = 3`,
  so the runtime rejects other characters as they are typed; the range
  check lives in `problems`.
- `Next` on the last step calls `Exit(w.Answers())`; `ui.Run` returns that
  value, which `main` prints as JSON. Escape makes `Run` return `nil`.

Add a step by composing another `Vertical` with the id `step-3` and the
class `step`, appending its name to `Steps` and its checks to `problems`.

## Test

`main_test.go` drives the wizard headless with
[`tuitest.RunTest`](../../../docs/go.md#testing), the way a user would: it
types, presses Enter and Tab, clicks buttons, picks a plan in the drop-down,
goes back and submits, then checks the `Answers` that `Close` returns.

```sh
go test ./...
```

In a Termite checkout, CI runs it against the library built from source
(see [the cookbook guide](../../../docs/cookbook.md#python-and-go-starters)):

```sh
cargo build --locked -p termite-tui-ffi
python3 tests/verify_cookbook_bindings.py --go-only
```
