# {{project-name}}

A chat client for the terminal, built with
[Termite](https://github.com/vanedaltro/termite) in immediate mode. Rooms
are listed on the left with unread counts, messages wrap under their
author, and a one-line composer sits at the bottom. It ships with a small
echo server that runs in the same process on `127.0.0.1`, so it needs no
network.

Started from the Termite cookbook:

```sh
cargo generate --git https://github.com/vanedaltro/termite cookbook/rust/chat-client --name {{project-name}}
```

## Run it

```sh
cargo run                               # start the loopback echo server and join it
cargo run -- --nick ada                 # choose a name
cargo run -- --connect 127.0.0.1:4000   # join another server speaking the same protocol
```

| Key | Does |
| --- | --- |
| typing, `Enter` | Compose and send a message |
| `Tab` `Ctrl+N` / `Ctrl+P` | Next and previous room |
| `PgUp` `PgDn` | Scroll the history |
| `/join ROOM`, `/nick NAME` | Join or create a room, change your name |
| `Esc` `Ctrl+C` | Quit |

## How it is built

- The protocol is one line per message with tab-separated fields:
  `ROOM\tTEXT` to the server and `ROOM\tAUTHOR\tTEXT` back (`encode`,
  `decode`). `echo_server` greets each client and has a bot named `echo`
  repeat every message.
- `TcpTransport` sends lines, and a reader thread posts each received line
  to the event loop with the terminal's `Waker`. The UI never blocks on the
  network: a line arrives in `App::update` as an `ImmediateEvent::Posted`
  between key presses.
- `App` talks to any `Transport`, so the tests use an in-process mock.
  Replace `TcpTransport` and the protocol functions to talk to a real
  service.

## Test it

```sh
cargo test                               # scripted sessions and snapshots
TERMITE_UPDATE_SNAPSHOTS=1 cargo test    # accept changed snapshots
```

`tests/app.rs` drives the client in a headless terminal with scripted keys
and posts the server's replies itself, so the frames compared with
`tests/snapshots` are deterministic. One test talks to the real loopback
echo server and waits for replies through the event loop with a deadline.
Commit the snapshot files; with `CI` set a missing or different snapshot
fails.

## License

MIT OR Apache-2.0, like Termite. Change it if you prefer another license.
