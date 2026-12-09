# {{project-name}}

A read-only git client for the terminal, built with
[Termite](https://github.com/vanedaltro/termite) in immediate mode. The
Status view lists changed files and the Log view lists commits; the right
side shows the diff of the selection. Everything is read through the `git`
command line, which must be installed.

Started from the Termite cookbook:

```sh
cargo generate --git https://github.com/vanedaltro/termite cookbook/rust/git-client --name {{project-name}}
```

## Run it

```sh
cargo run                    # the repository in the current directory
cargo run -- ~/src/project   # another repository
```

| Key | Does |
| --- | --- |
| `Tab`, `1`, `2` | Switch between Status and Log |
| `↑` `↓` | Select a file or commit |
| `PgUp` `PgDn` `Space` | Scroll the diff |
| `r` | Run `status` and `log` again |
| `q` `Esc` | Quit |

Staged-only files show `git diff --cached`, other changes `git diff`, an
untracked file its content, and a commit `git show --stat --patch`.

## Read-only by design

The app runs only `status`, `log`, `diff` and `show`, with
`GIT_OPTIONAL_LOCKS=0` so not even the index is refreshed; it is safe next
to an editor or another git command. Output-format settings (colors, path
quoting, diff prefixes) are pinned on the command line, so the parsers do
not depend on your git configuration. To add actions such as staging or
committing, add a key in `App::update` that runs the command and then
`App::refresh`.

## How it is built

- `Repo::git` runs one git command and returns its output; `parse_status`
  and `parse_log` turn the output into data and are tested on their own.
- `App::update` applies one event and `App::draw` paints the screen;
  neither touches the terminal.
- `run` is the event loop: draw, wait for an event, apply it.

## Test it

```sh
cargo test                               # scripted sessions and snapshots
TERMITE_UPDATE_SNAPSHOTS=1 cargo test    # accept changed snapshots
```

`tests/app.rs` builds a scratch repository with fixed names and dates and
with your git configuration ignored, so commit hashes match everywhere. It
drives the app in a headless terminal with scripted keys, checks that the
index is untouched and compares the screen with `tests/snapshots`. Commit
the snapshot files; with `CI` set a missing or different snapshot fails.

## License

MIT OR Apache-2.0, like Termite. Change it if you prefer another license.
