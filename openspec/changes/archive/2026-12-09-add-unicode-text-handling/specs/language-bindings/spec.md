## ADDED Requirements

### Requirement: Text handling in the protocol and ABI
Under a new ABI minor version, the document and workspace protocols SHALL add a text width setting and state reply, the `direction` style property, a `bidi` session setting, an editor `caret_movement` option, the `text` and `compose` inputs, editor state with grapheme, column and preedit positions beside the byte offsets, and an optional caret in browser and WebAssembly frames, each discoverable by feature name.

#### Scenario: Feature discovery
- GIVEN a library with this change
- WHEN a client requests `feature_capabilities`
- THEN the reply SHALL include `text_width_profiles`, `text_width_probe`, `bidi_text`, `text_input` and `input_composition`

### Requirement: Additive text handling ABI
The text handling additions SHALL be additive: existing requests and replies, the binary snapshot layout and ABI 1.0 clients SHALL keep working, and no capability bit SHALL be required.

#### Scenario: Old clients unaffected
- GIVEN every existing replay fixture
- WHEN it replays against the new library
- THEN every reply SHALL be unchanged

### Requirement: Corpus in every language
The C, C++, Python, Go and Lua consumers SHALL replay a fixture that paints every corpus line in a label and a field and SHALL receive the same cells, widths and editor state as Rust.

#### Scenario: Six-language corpus replay
- GIVEN the corpus replay fixture
- WHEN the consumer suite replays it in all six languages
- THEN every language SHALL report identical replies
