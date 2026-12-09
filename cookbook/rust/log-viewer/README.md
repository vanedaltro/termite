# {{project-name}}

A log viewer for the terminal, built with [Termite](https://github.com/vanedaltro/termite)
in immediate mode. It follows a file as it grows (like `tail -f`), shows
each line's level in a colored gutter, hides lines below a chosen level,
filters by text and highlights search matches.

Started from the Termite cookbook:

```sh
cargo generate --git https://github.com/vanedaltro/termite cookbook/rust/log-viewer --name {{project-name}}
```

## Run it

```sh
cargo run -- /var/log/app.log   # follow a file
cargo run -- --demo             # follow a sample log that keeps growing
```

| Key | Does |
| --- | --- |
| `↑` `↓` `PgUp` `PgDn` `Home` | Scroll; scrolling up stops following |
| `End` | Jump to the newest line and follow again |
| `/` | Search; matches are highlighted |
| `n` `N` | Next and previous match |
| `f` | Show only lines containing a text |
| `1` to `5` | Lowest level shown: error, warn, info, debug, trace |
| `Esc` | Clear the search and the filter |
| `q` | Quit |

A level is the first word in a line that names one (`ERROR`, `warn`,
`[info]`, `level=debug`). A line without one, such as a stack trace,
belongs to the line before it. A file that shrinks (rotated or truncated)
is read again from the start.

## How it is built

- `src/lib.rs` holds the whole app. `App::update` applies one event and
  `App::draw` paints the screen from the state; neither touches the
  terminal. `Follower` reads the bytes appended to the file since the last
  poll.
- `run` is the event loop: draw, wait up to 250 ms for input, apply it. A
  wait that times out is when the file is polled.
- `src/main.rs` opens the terminal and calls `run`.

## Test it

```sh
cargo test                               # scripted sessions and snapshots
TERMITE_UPDATE_SNAPSHOTS=1 cargo test    # accept changed snapshots
```

`tests/app.rs` writes a log file, drives the app in a headless terminal
with scripted keys (the same `update` the event loop calls), appends to the
file and compares the screen with `tests/snapshots`. Commit the snapshot
files; with `CI` set a missing or different snapshot fails.

## License

MIT OR Apache-2.0, like Termite. Change it if you prefer another license.
