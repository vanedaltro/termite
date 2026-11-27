# Build input and navigation

## Why

Applications need consistent interaction across live terminals and language bindings. A workspace example will exercise input routing, screen transitions, and command discovery together.

## What changes

- Normalize keyboard, pointer, wheel, paste, terminal focus, and resize events. Declare transport capability defaults and fallbacks.
- Route input to the active focus or capture owner. Add scoped shortcuts, traversal, explicit focus, and discoverable key hints.
- Add named screen stacks, modal results, popovers, tooltips, notifications, and a searchable command palette.
- Verify the same workspace interactions through Rust, C, C++, Python, Go, and Lua, plus live terminal behavior on Linux and macOS.

## Capabilities

### New capabilities

- `input-and-navigation`: Shared input routing, focus, screen stack, overlays, and command discovery.

### Modified capabilities

## Impact

Extends the native session and the additive negotiated dashboard ABI. The foundation counter and dashboard replay are regression gates. The upstream parity change remains the broader project plan.
