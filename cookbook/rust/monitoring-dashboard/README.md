# {{project-name}}

A monitoring dashboard for the terminal, built with
[Termite](https://github.com/vanedaltro/termite) in immediate mode. Gauges
show resource use, sparklines the request rate and network traffic, a table
every service with its health, and a chart the latency of the selected
service. The numbers come from a deterministic simulation; plug in your own
source to watch real systems.

Started from the Termite cookbook:

```sh
cargo generate --git https://github.com/vanedaltro/termite cookbook/rust/monitoring-dashboard --name {{project-name}}
```

## Run it

```sh
cargo run
```

| Key | Does |
| --- | --- |
| `↑` `↓` | Select a service; the latency chart follows it |
| `s` | Sort the table by name, rate, p99 latency or health |
| `Space` | Pause and resume sampling |
| `q` `Esc` | Quit |

A service is degraded above 1% errors or 400 ms p99 latency and failing
above 5% errors. In the simulation, the payments service has a bad minute
every few minutes.

## How it is built

- `Source` is where numbers come from: `sample(tick)` returns a `Sample`
  with resource use, traffic and one `ServiceSample` per service.
  `Simulated` depends only on the tick, so every run and every test sees
  the same data. Implement `Source` to read your metrics instead.
- `App` keeps the last two minutes of samples. `App::update` applies one
  event (`None` means "time for a sample") and `App::draw` paints the
  screen with Termite's `LineGauge`, `Sparkline` and `ChartPresentation`
  widgets; neither touches the terminal.
- `run` is the event loop: it waits for input until the next sample is due
  and takes one every second, even while keys keep arriving.

## Test it

```sh
cargo test                               # scripted sessions and snapshots
TERMITE_UPDATE_SNAPSHOTS=1 cargo test    # accept changed snapshots
```

`tests/app.rs` takes samples by calling `update(None)`, drives the app in a
headless terminal with scripted keys and compares the screen with
`tests/snapshots`. Commit the snapshot files; with `CI` set a missing or
different snapshot fails.

## License

MIT OR Apache-2.0, like Termite. Change it if you prefer another license.
