## ADDED Requirements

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

### Requirement: Upstream integrations and assets
Termite SHALL provide equivalent public behavior for the pinned catalog, with opt-in native integrations where appropriate. Python subclasses and Rich objects, Rust trait and macro shapes, upstream devtool protocols and branded assets SHALL be documented as upstream-specific interfaces or assets with the Termite equivalent identified.

#### Scenario: Upstream integrations and assets conformance
- GIVEN a developer evaluates an upstream API or branded demo against the catalog
- WHEN they follow its coverage entry
- THEN they find a Termite requirement and an explicit equivalence or integration profile
