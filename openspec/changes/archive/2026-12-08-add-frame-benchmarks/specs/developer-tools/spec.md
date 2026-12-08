## ADDED Requirements

### Requirement: Terminal output measurement
The testing module SHALL return the bytes the default fullscreen terminal adapter writes to replace one frame with another, using the adapter's own cell diff and escape sequence writer. A missing previous frame, or a previous frame of another size, SHALL count as an erased screen.

#### Scenario: Only changed cells are written
- GIVEN two headless frames that differ in one character of a label
- WHEN the bytes to replace the first frame with the second are requested
- THEN they SHALL contain the changed character and a style reset but not the unchanged text, and replacing a frame with itself SHALL write nothing

#### Scenario: A resized frame repaints
- GIVEN a previous frame of another size than the new frame
- WHEN the bytes to replace it are requested
- THEN they SHALL equal the bytes for the new frame on an erased screen

### Requirement: Frame benchmark suite
The repository SHALL provide an unpublished benchmark crate with criterion benchmarks for full redraws of the system monitor and the widget gallery at 120x40 and 300x100, a label update, scrolling a 100,000-row table and log, pushing 1 and 1,000 points into a live chart, replacing a 500-rule stylesheet, and submitting a scene as protocol JSON. No published crate SHALL depend on it.

#### Scenario: The suite runs in the test pass
- GIVEN `cargo test --workspace --all-targets`
- WHEN the benchmark target runs without `--bench`
- THEN every scenario SHALL build and draw a frame without timing it

### Requirement: Per-frame measurements
For each benchmark scenario the suite SHALL report the median frame time, the heap allocations per frame and the bytes written to the terminal per frame.

#### Scenario: Measurements match the work
- GIVEN the label update and the full redraw of the system monitor at 120x40
- WHEN both are measured with the counting allocator installed
- THEN the label update SHALL write fewer than a twentieth of the full redraw's terminal bytes, both SHALL report allocations, and the full redraw SHALL allocate more

#### Scenario: Scrolling rewrites the visible rows
- GIVEN the table and log scenarios with 100,000 rows each
- WHEN each frame scrolls by one row
- THEN each frame SHALL differ from the previous one and write more than ten times the bytes of a label update

### Requirement: Benchmark regression gate
Continuous integration SHALL run the criterion suite on every pull request against the base branch measured on the same runner in three interleaved rounds, and SHALL fail when a gated benchmark's median per-round slowdown exceeds 15% and every round is more than 7.5% slower. Ungated benchmarks and benchmarks without a baseline SHALL be reported without failing.

#### Scenario: A real regression fails
- GIVEN a gated benchmark 26% to 35% slower in each of three rounds
- WHEN the gate compares the rounds
- THEN it SHALL report the benchmark as regressed and exit with a failure

#### Scenario: Noise does not fail
- GIVEN a gated benchmark 60% slower in one round and within 2% in the other two, and another 25% and 30% slower in two rounds but 4% in the third
- WHEN the gate compares the rounds
- THEN neither SHALL be reported as regressed

#### Scenario: A missing gated benchmark fails
- GIVEN results in which a gated benchmark did not run
- WHEN the gate compares them
- THEN it SHALL fail and name the missing benchmark

### Requirement: Cross-framework comparison
The repository SHALL provide equivalent dashboard, 10,000-line log and counter apps for Ratatui, Termite in Rust, Termite's Python app layer and Textual, and one runner that drives each app through a fixed-size pseudo-terminal and reports time per frame from key to last output byte, bytes per frame and peak memory. The comparison SHALL run only on demand.

#### Scenario: The runner measures a known app
- GIVEN a raw-mode test program that asks for the cursor position, prints the terminal size and then 13 bytes per key
- WHEN the runner's self-test drives it for five keys in a 97x31 pseudo-terminal
- THEN the cursor query SHALL be answered, the program SHALL see 97x31, every step SHALL measure 13 bytes, and the exit status and peak memory SHALL be read

### Requirement: Isolated comparison projects
The Ratatui comparison app SHALL build from its own manifest and lockfile outside the Termite workspace, and the published results SHALL state the machine, the exact versions and the method.

#### Scenario: Ratatui stays out of Termite's graph
- GIVEN the comparison apps in `benchmarks/compare`
- WHEN the dependency profile verifier runs over the workspace manifests, lockfile and every release profile
- THEN no Ratatui package SHALL appear
