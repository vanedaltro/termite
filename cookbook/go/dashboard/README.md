# Monitoring dashboard (Go)

Live gauges for CPU and memory, a large requests-per-second counter,
history sparklines, a service table and an alert when the error rate
climbs. The numbers come from a seeded random walk, so it runs anywhere;
swap in your own source to watch something real. It is built on the
[`ui` component layer](../../../docs/go.md) and matches the
[Python dashboard](../../python/dashboard/README.md).

```sh
go run .
```

| Key | Action |
| --- | --- |
| P | pauses or resumes sampling |
| D | switches between the dark and light themes |
| Ctrl+Q, Escape | quits |

## Start your own copy

The `replace` line in `go.mod` builds this starter against the bindings in
this checkout, which is how CI tests it. In a copy outside the repository,
delete that line and fetch the published module and the C library it links
(see [the installation guide](../../../docs/install.md#go-module-and-installer)):

```sh
go mod edit -dropreplace github.com/vanedaltro/termite/bindings/go
eval "$(go run github.com/vanedaltro/termite/bindings/go/cmd/termite-install@v0.6.0)"
go get github.com/vanedaltro/termite/bindings/go@v0.6.0
go run .
```

The installer prints the cgo settings (`CGO_CFLAGS`, `CGO_LDFLAGS`) for the
prebuilt library; `eval` applies them to the shell.

## How it works

- `SetInterval(SampleInterval, d.refresh)` takes a sample on the session
  clock and updates a `ProgressBar` per gauge, the `Digits` counter, three
  `Sparkline` widgets and the `DataTable`.
- The table gets a row per service the first time it is seen, keyed by the
  service name, and `UpdateCell` rewrites that row's cells afterwards.
- `checkAlert` remembers whether the error rate was above `AlertErrorRate`,
  so `Notify(..., ui.WithSeverity(ui.SeverityError))` fires once per crossing rather than
  on every sample. `Dashboard.Alerts` lists the alerts raised so far.
- Timer callbacks, handlers and actions all run on the UI goroutine, so the
  dashboard's fields need no locks.

## Use real metrics

`Metrics` is an interface with one method, `Sample() Sample`; pass your
implementation to `NewDashboard`. The test's `scripted` type is a complete,
minimal one to start from. For host metrics, fill `Sample.CPU` and
`Sample.Memory` from a library such as
[gopsutil](https://pkg.go.dev/github.com/shirou/gopsutil/v4).

`Sample` runs on the UI goroutine and must return quickly. A source that
waits on the network belongs in a worker (`App.RunWorker`) that hands each
sample to the UI goroutine with `Worker.Post` or `App.Do`, as the
[Go guide](../../../docs/go.md#timers-workers-and-goroutines) describes.

## Test

`main_test.go` drives the dashboard headless with
[`tuitest.RunTest`](../../../docs/go.md#testing). It moves the session clock
one sample at a time, checks the history length, pauses and resumes, and
feeds scripted error rates to check that an alert fires once per crossing.

```sh
go test ./...
```

In a Termite checkout, CI runs it against the library built from source
(see [the cookbook guide](../../../docs/cookbook.md#python-and-go-starters)):

```sh
cargo build --locked -p termite-tui-ffi
python3 tests/verify_cookbook_bindings.py --go-only
```
