# portability-contract Specification

## Purpose
Define the evidence required for shared behavior across Rust, C, C++,
Python, Go and Lua, including compatible installs and declared runtime
profiles.

## Requirements

### Requirement: Feature and API coverage
Each shared graphical feature SHALL be reachable from Rust, C, C++, Python, Go and Lua using documented APIs and emit equivalent semantic results. A language-specific mechanism SHALL have a documented behavioral equivalent or a bounded host-specific support profile. Release verification SHALL record at least one applicable render or behavior assertion for each named widget and style property in the pinned inventory.

#### Scenario: Feature and API coverage conformance
- GIVEN a release claims coverage for a catalog requirement
- WHEN its conformance suite runs against staged consumer artifacts
- THEN all applicable languages SHALL pass the fixture and report any host-specific profile or unsupported transport

### Requirement: Compatibility and installed artifacts
Termite SHALL expose version and capability discovery, additive feature negotiation within a compatible ABI, documented ownership and feature availability, and clean build or installation paths for the declared target matrix.

#### Scenario: Compatibility and installed artifacts conformance
- GIVEN an older client loads a compatible library with added features
- WHEN it requests a previously supported action and a capability it does not recognize
- THEN existing behavior remains usable and unsupported feature requests return an explicit result

#### Scenario: Discover the installed capability catalog
- GIVEN a selected release's installed C header and shared library
- WHEN a foreign consumer negotiates document capabilities
- THEN the bindings SHALL expose the names and bit values defined by the installed header
- AND the loaded library SHALL report the declared capability mask

#### Scenario: Rebuild the original ABI clients against the candidate
- GIVEN the original ABI 1.0 headers, wrappers, and counter sources and the candidate shared library are available
- WHEN C, C++, Python, Go, and Lua run those counters against the installed candidate
- THEN their actions, styled snapshots, and live resize match the original contracts
- AND Escape and Ctrl+C each restore the terminal modes
- AND the installed runner reads verification scripts from the selected candidate archive

#### Scenario: Install from a selected source archive
- GIVEN a committed source archive and an independent consumer workspace
- WHEN each language follows the documented source install procedure
- THEN Rust, C, C++, Python, Go and Lua SHALL produce the expected counter actions and styled frames
- AND the installed conformance runner SHALL exercise the full shared fixture suite with a separate installation prefix

### Requirement: Upstream integrations and assets
Termite SHALL provide equivalent public behavior for the pinned catalog, with opt-in native integrations where appropriate. Python subclasses and Rich objects, Rust trait and macro shapes, upstream devtool protocols and branded assets SHALL be documented as upstream-specific interfaces or assets with the Termite equivalent identified.

#### Scenario: Upstream integrations and assets conformance
- GIVEN a developer evaluates an upstream API or branded demo against the catalog
- WHEN they follow its coverage entry
- THEN they find a Termite requirement and an explicit equivalence or integration profile

### Requirement: Complete Textual terminal UI coverage

The parity release SHALL provide observable equivalents for the full documented terminal UI capabilities in Textual 8.2.8 through Termite's APIs. The published support matrix SHALL link each applicable capability to a passing case and document terminal fallbacks.

#### Scenario: Verify the pinned Textual catalog

- GIVEN a catalog reconciled with the pinned documentation and public exports for widgets, content, editing, layout, scrolling, styles, themes, animation, input, screens and application runtime
- WHEN the release conformance suite runs against the six installed consumer APIs and the declared terminal profiles
- THEN every documented terminal UI behavior has a passing observable equivalent on applicable profiles
- AND the published support matrix links each behavior to its assertion, applicable APIs and any terminal fallback
