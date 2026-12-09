# {{project-name}}

A multi-step form wizard for the terminal, built with
[Termite](https://github.com/vanedaltro/termite) in immediate mode. It signs
a user up in three steps (account, plan, details) and ends on a summary.
Each step is validated before the wizard moves on, errors appear under
their fields, and going back keeps everything typed so far.

Started from the Termite cookbook:

```sh
cargo generate --git https://github.com/vanedaltro/termite cookbook/rust/form-wizard --name {{project-name}}
```

## Run it

```sh
cargo run
```

| Key | Does |
| --- | --- |
| `Tab` `↓` / `Shift+Tab` `↑` | Next and previous field or button |
| `Enter` | Continue (validates the step); on a button, presses it |
| `Esc` | Back one step |
| `←` `→` `Space` | Change a choice; `Space` toggles a check box |
| `Ctrl+C` | Quit |

The Back and Next buttons also take mouse clicks. After the summary is
confirmed, the binary prints the answers.

## How it is built

- `src/lib.rs` holds the whole app. `App::new` lists the steps and their
  fields; `App::validate` holds the rules, which may read other fields (the
  seat count depends on the plan, and paid plans need a company name).
  `App::update` applies one event and `App::draw` paints the screen; neither
  touches the terminal.
- `run` is the event loop: draw, wait for an event, apply it.
- `src/main.rs` opens the terminal, calls `run` and prints the result.

To make your own form, change the steps in `App::new` and the rules in
`App::validate`; the drawing and the focus order follow the data.

## Test it

```sh
cargo test                               # scripted sessions and snapshots
TERMITE_UPDATE_SNAPSHOTS=1 cargo test    # accept changed snapshots
```

`tests/app.rs` drives the wizard in a headless terminal with scripted keys
and clicks (the same `update` the event loop calls) and compares the screen
with `tests/snapshots`. Commit the snapshot files; with `CI` set a missing
or different snapshot fails.

## License

MIT OR Apache-2.0, like Termite. Change it if you prefer another license.
