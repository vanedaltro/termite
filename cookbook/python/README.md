# Python cookbook starters

Single-file apps on the [`termite_tui.app` layer](../../docs/python-apps.md),
each runnable with `pipx run` thanks to its PEP 723 inline metadata:

| Starter | Run | What it shows |
| --- | --- | --- |
| [Log viewer](log_viewer/README.md) | `pipx run log_viewer.py [FILE]` | Following a file, filtering, a level drop-down, pausing |
| [Form wizard](form_wizard/README.md) | `pipx run form_wizard.py` | Multi-step form, validation, returning a result |
| [Monitoring dashboard](dashboard/README.md) | `pipx run dashboard.py` | Gauges, sparklines, a live table, alerts |

Each directory holds the app, a README and a headless `run_test` test. The
[cookbook guide](../../docs/cookbook.md#python-and-go-starters) explains how
to run them and how CI checks them against the library built from source.
The same apps exist in Go under [`cookbook/go`](../go/README.md).
