# Go cookbook starters

Small `go run` modules on the [`ui` component layer](../../docs/go.md):

| Starter | Run | What it shows |
| --- | --- | --- |
| [Log viewer](log_viewer/README.md) | `go run . [FILE]` | Following a file, filtering, a level drop-down, pausing |
| [Form wizard](form_wizard/README.md) | `go run .` | Multi-step form, validation, returning a result |
| [Monitoring dashboard](dashboard/README.md) | `go run .` | Gauges, sparklines, a live table, alerts |

Each directory is its own module with the app (`main.go`), a README and a
headless `tuitest.RunTest` test (`main_test.go`). Its `go.mod` replaces the
bindings module with this checkout for CI; each README shows how to use the
published module in a copy of your own. The
[cookbook guide](../../docs/cookbook.md#python-and-go-starters) explains how
CI checks them. The same apps exist in Python under
[`cookbook/python`](../python/README.md).
