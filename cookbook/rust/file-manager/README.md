# {{project-name}}

A two-pane file manager for the terminal, built with
[Termite](https://github.com/vanedaltro/termite) in immediate mode. Browse
two directories side by side with a preview of the selection underneath,
copy files between the panes, create directories and delete entries.
Nothing is replaced or deleted without a confirmation, and the default
answer is always "no".

Started from the Termite cookbook:

```sh
cargo generate --git https://github.com/vanedaltro/termite cookbook/rust/file-manager --name {{project-name}}
```

## Run it

```sh
cargo run                    # both panes in the current directory
cargo run -- ~/src /tmp      # choose the left and right directories
```

| Key | Does |
| --- | --- |
| `↑` `↓` `Home` `End` | Move the selection |
| `Enter` `→` | Open a directory |
| `Backspace` `←` | Go to the parent directory |
| `Tab` | Switch panes |
| `c` `F5` | Copy the selected file to the other pane; asks before replacing |
| `n` `F7` | New directory |
| `d` `Delete` `F8` | Delete the selection after a confirmation |
| `.` | Show or hide dotfiles |
| `q` | Quit |

In a confirmation, only `y` goes ahead; every other key cancels. Deleting
removes files and empty directories only, never a whole tree, and copying
handles files only. New directory names cannot contain a path separator or
`..`.

## How it is built

- `src/lib.rs` holds the whole app. `Pane` lists a directory, `Dialog`
  holds a question waiting for an answer and `Pending` the change it would
  make. `App::update` applies one event and `App::draw` paints the screen;
  neither touches the terminal.
- `run` is the event loop: draw, wait for an event, apply it.
- `src/main.rs` opens the terminal and calls `run`.

## Test it

```sh
cargo test                               # scripted sessions and snapshots
TERMITE_UPDATE_SNAPSHOTS=1 cargo test    # accept changed snapshots
```

`tests/app.rs` builds a scratch directory tree, drives the app in a
headless terminal with scripted keys (the same `update` the event loop
calls), checks the files on disk and compares the screen with
`tests/snapshots`. Commit the snapshot files; with `CI` set a missing or
different snapshot fails.

## License

MIT OR Apache-2.0, like Termite. Change it if you prefer another license.
