# termite-render

The alloc-only cell renderer and frame format behind
[Termite](https://github.com/vanedaltro/termite), a terminal UI runtime with
C, C++, Python, Go and Lua bindings.

It needs only `alloc`, so it builds for bare-metal targets such as
`thumbv7em-none-eabihf`. Most applications use the
[`termite-tui`](https://crates.io/crates/termite-tui) crate instead, which
re-exports what it needs. See the
[alloc-only rendering guide](https://github.com/vanedaltro/termite/blob/main/docs/alloc-rendering.md).

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT) at your option.
