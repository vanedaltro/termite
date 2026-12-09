# Monitoring dashboard (Python)

Live gauges for CPU and memory, a large requests-per-second counter,
history sparklines, a service table and an alert when the error rate
climbs. The numbers come from a seeded random walk, so it runs anywhere;
swap in your own source to watch something real.

```sh
pipx run dashboard.py
```

`dashboard.py` is a single file with [PEP 723](https://peps.python.org/pep-0723/)
inline metadata (`dependencies = ["termite-tui>=0.5"]`), so `pipx run`
(pipx 1.4 or later) installs [`termite-tui`](../../../docs/install.md#from-pypi)
into a cached environment and runs it. The wheel bundles the native library.
With `termite-tui` already installed, `python3 dashboard.py` works too.

| Key | Action |
| --- | --- |
| P | pauses or resumes sampling |
| D | switches between the dark and light themes |
| Ctrl+Q, Escape | quits |

## How it works

- `set_interval(SAMPLE_SECONDS, self.refresh_metrics)` takes a sample on
  the session clock and updates a `ProgressBar` per gauge, the `Digits`
  counter, three `Sparkline` widgets and the `DataTable`.
- The table gets a row per service the first time it is seen, keyed by the
  service name, and `update_cell()` rewrites that row's cells afterwards.
- `check_alert()` remembers whether the error rate was above
  `ALERT_ERROR_RATE`, so `notify(..., severity="error")` fires once per
  crossing rather than on every sample.

## Use real metrics

Anything with a `sample()` method that returns a `Sample` can feed the
dashboard (the `Metrics` protocol): pass it as `Dashboard(metrics=...)`.
For host metrics, add [psutil](https://pypi.org/project/psutil/) to the
`dependencies` list and fill `Sample.cpu` and `Sample.memory` from
`psutil.cpu_percent()` and `psutil.virtual_memory().percent`. The test's
`Scripted` class is a complete, minimal source to start from.

`sample()` runs in the app's loop. A source that waits on the network
belongs in a `@work` worker that posts its results back; see the
[Python application guide](../../../docs/python-apps.md#async-handlers-and-workers).

## Test

`test_dashboard.py` drives the dashboard headless with
[`run_test`](../../../docs/python-apps.md#test-apps-with-run_test). It moves
the session clock one sample at a time, checks the history length, pauses
and resumes, and feeds scripted error rates to check that an alert fires
once per crossing. Run it from this directory with `termite-tui` installed
(`python3 -m pip install termite-tui pytest`):

```sh
python3 test_dashboard.py      # or: pytest
```

In a Termite checkout, CI runs it against the library built from source
(see [the cookbook guide](../../../docs/cookbook.md#python-and-go-starters)):

```sh
cargo build --locked -p termite-tui-ffi
python3 tests/verify_cookbook_bindings.py --python-only
```
