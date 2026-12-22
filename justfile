# Termite development tasks. Run `just` to list them, `just <recipe>` to run one.
#
# Override tools through the environment, for example:
#   GO=/usr/local/go/bin/go LUA=lua5.4 LUA_PKG_CONFIG=lua5.4 just consumers

set shell := ["bash", "-euo", "pipefail", "-c"]
set positional-arguments := false

# Rust version the workspace promises to build with (`rust-version` in Cargo.toml).
msrv := "1.88.0"

# Shared library suffix for the C ABI.
dylib := if os() == "macos" { "dylib" } else { "so" }
ffi_lib := justfile_directory() / "target/debug/libtermite_ffi." + dylib

# Go: the repository-local toolchain when present, otherwise `go` on PATH.
local_go := justfile_directory() / "target/toolchains/go/bin/go"
go := env_var_or_default("GO", if path_exists(local_go) == "true" { local_go } else { "go" })

# Lua 5.4: interpreter and pkg-config name (Homebrew `lua@5.4` uses `lua`).
lua := env_var_or_default("LUA", "lua5.4")
lua_pkg := env_var_or_default("LUA_PKG_CONFIG", "lua5.4")

# Playwright for the Chromium checks and screenshots.
node_path := env_var_or_default("NODE_PATH", "/private/tmp/termite-playwright/node_modules")

# List every recipe.
default:
    @just --list --unsorted

# ─── Build ──────────────────────────────────────────────────────────────────

# Build the whole workspace (debug).
[group('build')]
build:
    cargo build --locked --workspace

# Build the whole workspace with optimizations.
[group('build')]
release:
    cargo build --locked --workspace --release

# Build the C ABI library the C, C++, Python, Go and Lua bindings load.
[group('build')]
ffi:
    cargo build --locked -p termite-tui-ffi

# Build the `termite-tui` Python wheel with the bundled library into target/wheels.
[group('build')]
wheel:
    bindings/python/build-wheel.sh

# Install the newest built wheel in a fresh virtual environment and run it headless.
[group('test')]
wheel-check: wheel
    #!/usr/bin/env bash
    set -euo pipefail
    dir="$(cargo metadata --format-version 1 --no-deps | python3 -c 'import json, sys; print(json.load(sys.stdin)["target_directory"])')/wheels"
    tests/verify_python_wheel.sh "$(ls -t "$dir"/termite_tui-*.whl | head -n 1)"

# Type-check every crate, target and optional feature.
[group('build')]
check:
    cargo check --locked --workspace --all-features --all-targets

# Type-check on the minimum supported Rust version.
[group('build')]
msrv:
    RUSTUP_TOOLCHAIN={{ msrv }} cargo check --locked --workspace --all-features --all-targets

# Build the alloc-only renderer for a bare-metal ARM target.
[group('build')]
embedded:
    rustup target add thumbv7em-none-eabihf --toolchain {{ msrv }} >/dev/null
    RUSTUP_TOOLCHAIN={{ msrv }} cargo build --locked -p termite-embedded-example --target thumbv7em-none-eabihf

# Build the WebAssembly demo module (calculator, counter, system monitor, to-do) for the website.
[group('build')]
wasm:
    rustup target add wasm32-unknown-unknown >/dev/null
    cargo build --locked -p termite-web --target wasm32-unknown-unknown --profile wasm
    @echo "$(just _wasm-module)"

# Path of the module `just wasm` builds.
[private]
_wasm-module:
    @echo "$(cargo metadata --format-version 1 --no-deps | python3 -c 'import json, sys; print(json.load(sys.stdin)["target_directory"])')/wasm32-unknown-unknown/wasm/termite_web.wasm"

# Build and open the API documentation.
[group('build')]
doc:
    cargo doc --locked -p termite-tui --no-deps --open

# Check the API documentation as CI does: no warnings or broken links, with
# and without the optional features, and every documentation example passes.
[group('quality')]
doc-check:
    RUSTDOCFLAGS="-D warnings" cargo doc --locked --workspace --no-deps --all-features
    RUSTDOCFLAGS="-D warnings" cargo doc --locked -p termite-tui -p termite-render --no-deps
    cargo test --locked --doc --workspace --all-features

# Remove build output.
[group('build')]
clean:
    cargo clean

# ─── Quality ────────────────────────────────────────────────────────────────

# Format all Rust code.
[group('quality')]
fmt:
    cargo fmt --all

# Fail if any Rust code is unformatted.
[group('quality')]
fmt-check:
    cargo fmt --all -- --check

# Run clippy across every crate, target and feature, failing on warnings.
[group('quality')]
lint:
    cargo clippy --locked --workspace --all-targets --all-features -- -D warnings

# Validate the OpenSpec specifications strictly.
[group('quality')]
spec:
    openspec validate --all --strict

# Check the mixed-script text corpus against its manifest and ICU grapheme clusters.
[group('quality')]
corpus:
    node tests/verify_text_corpus.cjs

# Check that the README quick-start snippets match their source files.
[group('quality')]
snippets:
    python3 tests/verify_readme_snippets.py

# Check that the docs name existing recipes, paths, links, variables and ABI versions.
[group('quality')]
docs-check:
    python3 tests/verify_docs.py

# Compile the code samples in the guides (every language, or the ones named: rust, go, c, cpp, python, lua, data).
[group('quality')]
doc-samples *languages:
    python3 tests/verify_doc_samples.py {{ languages }}

# Check that the crates and the Python package share one version.
[group('quality')]
version-check:
    python3 tests/verify_versions.py

# Compare the public API of every language with the snapshots in tests/public-api and termite.symbols (needs cargo-public-api and the pinned nightly; see docs/stability.md).
[group('quality')]
api-check *surfaces:
    GO="{{ go }}" python3 tests/verify_api_drift.py {{ surfaces }}

# Regenerate the public API snapshots after an intended API change, then review and commit the diff.
[group('quality')]
api-snapshots *surfaces:
    GO="{{ go }}" python3 tests/verify_api_drift.py --update {{ surfaces }}

# Check the Rust crates against the last release with cargo-semver-checks (a 0.x minor may break; from 1.0 only a major may).
[group('quality')]
semver baseline=`git describe --tags --abbrev=0 --match 'v[0-9]*'`:
    cargo semver-checks check-release -p termite-tui -p termite-render --baseline-rev {{ baseline }}

# Check that no release profile pulls in a Ratatui package.
[group('quality')]
deps:
    RUSTUP_TOOLCHAIN={{ msrv }} python3 tests/verify_dependency_profiles.py

# Audit dependencies for advisories, license compatibility and sources (cargo-deny).
[group('quality')]
audit:
    cargo deny check

# Package the published crates as crates.io would, without uploading, verifying termite-tui against this checkout's termite-render.
[group('quality')]
package:
    cargo package --locked -p termite-render -p termite-tui --config 'patch.crates-io.termite-render.path="crates/termite-render"'

# Check the release packaging: archive script, pkg-config file, Homebrew formula, vcpkg port, rockspec, Go installer.
[group('quality')]
packaging:
    python3 tests/verify_packaging.py
    cd bindings/go && GOWORK=off "{{ go }}" test ./cmd/...

# Build this host's release C library archive into target/dist and install it as a user would.
[group('quality')]
archive-check:
    #!/usr/bin/env bash
    set -euo pipefail
    target="$(rustc -vV | sed -n 's/^host: //p')"
    version="$(python3 tests/verify_versions.py)"
    dir="$(cargo metadata --format-version 1 --no-deps | python3 -c 'import json, sys; print(json.load(sys.stdin)["target_directory"])')"
    cargo build --locked --release -p termite-tui-ffi
    packaging/scripts/package-c-archive.sh "$target" "$version" "$dir/release" "$dir/dist"
    packaging/scripts/smoke-c-archive.sh "$dir/dist/termite-$version-$target.tar.gz"
    GO="{{ go }}" packaging/scripts/smoke-go-install.sh "$dir/dist" "$version"

# ─── Test ───────────────────────────────────────────────────────────────────

# Run every Rust test (unit, integration, doc and example builds).
[group('test')]
test:
    cargo test --locked --workspace --all-targets

# Run the Rust tests on the minimum supported Rust version, as CI does.
[group('test')]
test-msrv:
    RUSTUP_TOOLCHAIN={{ msrv }} cargo test --locked --workspace --all-targets

# Run one integration test file, e.g. `just test-file select_menu`.
[group('test')]
test-file name *args:
    cargo test --locked -p termite-tui --test {{ name }} {{ args }}

# Run the tests whose names contain FILTER, showing their output.
[group('test')]
test-filter filter:
    cargo test --locked --workspace --all-targets {{ filter }} -- --nocapture

# Measure Rust test coverage (needs cargo-llvm-cov); `just coverage --open` shows the HTML report.
[group('test')]
coverage *args:
    cargo llvm-cov --locked --workspace {{ if args == "" { "--summary-only" } else { "--html " + args } }}

# Replay shared fixtures natively, e.g. `just replay` or `just replay select-search`.
[group('test')]
replay *fixtures:
    cargo build --locked -p termite-tui --example dashboard_replay
    python3 tests/replay_fixtures.py target/debug/examples/dashboard_replay {{ fixtures }}

# Replay every fixture through all six installed language APIs (about 10 minutes).
[group('test')]
consumers revision="HEAD":
    #!/usr/bin/env bash
    set -euo pipefail
    lua="{{ lua }}"; lua_pkg="{{ lua_pkg }}"
    # Prefer Homebrew's lua@5.4 when lua5.4 is not on PATH.
    if ! command -v "$lua" >/dev/null && command -v brew >/dev/null && prefix=$(brew --prefix lua@5.4 2>/dev/null) && [ -x "$prefix/bin/lua" ]; then
        export PATH="$prefix/bin:$PATH" PKG_CONFIG_PATH="$prefix/lib/pkgconfig${PKG_CONFIG_PATH:+:$PKG_CONFIG_PATH}"
        lua="$prefix/bin/lua"; lua_pkg=lua
    fi
    LUA="$lua" LUA_PKG_CONFIG="$lua_pkg" GO="{{ go }}" RUSTUP_TOOLCHAIN={{ msrv }} \
        tests/verify-consumers.sh --installed {{ revision }}

# Build the Lua module against LUA and LUA_PKG_CONFIG (default lua5.4; Lua 5.4 and 5.5 are supported) and run the Lua tests, counter and fixture replays.
[group('test')]
lua:
    LUA="{{ lua }}" LUA_PKG_CONFIG="{{ lua_pkg }}" tests/verify-lua.sh

# Run the Python and Go snapshot tests against the C ABI library.
[group('test')]
snapshot-bindings:
    GO="{{ go }}" tests/verify-snapshot-bindings.sh

# Run the Python and Go cookbook starters' headless tests against the C ABI library.
[group('test')]
cookbook-bindings *args:
    cargo build --locked -p termite-tui-ffi
    GO="{{ go }}" python3 tests/verify_cookbook_bindings.py {{ args }}

# Accept every Rust snapshot that changed (review the diff before committing).
[group('test')]
snapshots-update:
    TERMITE_UPDATE_SNAPSHOTS=1 cargo test --locked --workspace --all-targets

# Run the Tokio feature tests and drive the async dashboard in a pseudo-terminal.
[group('test')]
tokio:
    cargo test --locked -p termite-tui --features tokio --test tokio_events
    cargo test --locked -p termite-tui --features tokio --example async_dashboard
    cargo build --locked -p termite-tui --features tokio --example async_dashboard
    python3 tests/verify_transport.py --async-dashboard target/debug/examples/async_dashboard

# Run the immediate-mode tests and drive the immediate demo in a pseudo-terminal.
[group('test')]
immediate:
    cargo test --locked -p termite-tui --test immediate_mode
    cargo test --locked -p termite-tui --lib immediate
    cargo build --locked -p termite-tui --example immediate_demo
    python3 tests/verify_transport.py --immediate-demo "$(just _target)/debug/examples/immediate_demo"

# Answer the text width probe of the text_probe example in a pseudo-terminal (Unix).
[group('test')]
text-probe:
    cargo build --locked -p termite-tui --example text_probe
    python3 tests/verify_text_probe.py "$(just _target)/debug/examples/text_probe"

# Check the screen-reader transcript of the screen_reader example and the gallery in a pseudo-terminal (Unix).
[group('test')]
screen-reader:
    cargo build --locked -p termite-tui --example screen_reader --example gallery
    python3 tests/verify_screen_reader.py "$(just _target)/debug/examples/screen_reader" "$(just _target)/debug/examples/gallery"

# Test, lint and audit the optional Ratatui adapter (a separate workspace, never in a release profile).
[group('test')]
ratatui-compat:
    cargo fmt --manifest-path crates/termite-ratatui-compat/Cargo.toml -- --check
    cargo test --locked --manifest-path crates/termite-ratatui-compat/Cargo.toml
    cargo clippy --locked --manifest-path crates/termite-ratatui-compat/Cargo.toml --all-targets -- -D warnings
    cargo deny --manifest-path crates/termite-ratatui-compat/Cargo.toml check

# Instantiate the third-party widget template out of tree and run its checks, then test the example widgets.
[group('test')]
widgets:
    python3 tests/verify_widget_template.py
    cargo test --locked -p termite-widget-knob -p termite-widget-gantt

# Instantiate the Rust cookbook starters out of tree and run their format, lint and snapshot tests.
[group('test')]
cookbook *args:
    python3 tests/verify_cookbook.py {{ args }}

# The Cargo target directory (honours CARGO_TARGET_DIR).
[private]
_target:
    @cargo metadata --format-version 1 --no-deps | python3 -c 'import json, sys; print(json.load(sys.stdin)["target_directory"])'

# Run the criterion frame benchmarks; extra arguments go to criterion, e.g. `just bench label_update`.
[group('test')]
bench *args:
    cargo bench --locked -p termite-bench --bench frames -- {{ args }}

# Print frame time, allocations and terminal bytes per frame for every benchmark scenario.
[group('test')]
bench-report *args:
    cargo run --locked --release -p termite-bench --bin frame-report -- {{ args }}

# Compare Ratatui, Termite (Rust and Python) and Textual through a pseudo-terminal (Unix).
[group('test')]
bench-compare *args:
    python3 benchmarks/compare/run.py --build
    python3 benchmarks/compare/run.py --markdown {{ args }}

# Build the site with the WebAssembly demos (and without them) and drive them in Chromium.
[group('test')]
wasm-check: wasm
    #!/usr/bin/env bash
    set -euo pipefail
    out=$(mktemp -d)
    trap 'rm -rf "$out"' EXIT
    GO={{ go }} python3 site/build.py --wasm "$(just _wasm-module)" --out "$out/live"
    GO={{ go }} python3 site/build.py --out "$out/plain"
    NODE_PATH={{ node_path }} node tests/verify_wasm.cjs "$out/live" "$out/plain" --chromium-single-process

# Run the browser transport checks in Chromium.
[group('test')]
browser:
    cargo build --locked -p termite-tui --features browser --example browser --example dashboard_replay
    NODE_PATH={{ node_path }} node tests/verify_browser.cjs \
        target/debug/examples/browser target/debug/examples/dashboard_replay --chromium-single-process

# Drive the quick start, gallery, image fallback and system monitor in tmux, GNU Screen and xterm.js.
[group('test')]
real-terminals:
    cargo build --locked -p termite-tui --example quickstart --example gallery --example image_viewer --example system_monitor
    python3 tests/verify_real_terminals.py tmux "$(just _examples-dir)"
    python3 tests/verify_real_terminals.py screen "$(just _examples-dir)"
    NODE_PATH={{ node_path }} node tests/verify_xterm_js.cjs "$(just _examples-dir)" --chromium-single-process

[private]
_examples-dir:
    @echo "$(cargo metadata --format-version 1 --no-deps | python3 -c 'import json, sys; print(json.load(sys.stdin)["target_directory"])')/debug/examples"

# Catch locally what used to fail only in CI: strict C/C++, Windows and Linux targets, mypy, go vet, sleeps, specs.
[group('test')]
preflight *steps:
    GO="{{ go }}" tests/preflight.sh {{ steps }}

# ─── Fuzz ───────────────────────────────────────────────────────────────────

# Nightly toolchain for cargo-fuzz (the one CI pins).
fuzz_toolchain := env_var_or_default("FUZZ_TOOLCHAIN", "nightly")

# Build the seed corpora in fuzz/corpus from the replay fixtures.
[group('fuzz')]
fuzz-seed:
    python3 fuzz/seed_corpus.py

# Build every fuzz target (needs nightly Rust and `cargo install cargo-fuzz`).
[group('fuzz')]
fuzz-build:
    cd fuzz && cargo +{{ fuzz_toolchain }} fuzz build

# Fuzz one target for SECONDS, e.g. `just fuzz scene_document 120`; `just fuzz-list` names them.
[group('fuzz')]
fuzz target seconds="120": fuzz-seed
    cd fuzz && cargo +{{ fuzz_toolchain }} fuzz run {{ target }} -- $(test -f corpus/{{ target }}.dict && echo "-dict=$PWD/corpus/{{ target }}.dict") -max_total_time={{ seconds }} -timeout=30 -rss_limit_mb=4096

# Fuzz every target for SECONDS each.
[group('fuzz')]
fuzz-all seconds="60": fuzz-seed
    #!/usr/bin/env bash
    set -euo pipefail
    cd fuzz
    for target in $(cargo +{{ fuzz_toolchain }} fuzz list); do
        cargo +{{ fuzz_toolchain }} fuzz run "$target" -- $(test -f "corpus/$target.dict" && echo "-dict=$PWD/corpus/$target.dict") -max_total_time={{ seconds }} -timeout=30 -rss_limit_mb=4096
    done

# List the fuzz targets.
[group('fuzz')]
fuzz-list:
    cd fuzz && cargo +{{ fuzz_toolchain }} fuzz list

# Re-run one crashing input, e.g. `just fuzz-repro chart_values fuzz/artifacts/chart_values/crash-...`.
[group('fuzz')]
fuzz-repro target file:
    input="$(cd "{{ invocation_directory() }}" && realpath "{{ file }}")" && cd fuzz && cargo +{{ fuzz_toolchain }} fuzz run {{ target }} "$input"

# Fast local gate: format, Rust tests, native replay, specs, text corpus, README snippets, docs references and versions.
[group('test')]
verify: fmt-check test replay spec corpus snippets docs-check version-check

# Everything CI runs, plus the browser and all-feature checks.
[group('test')]
ci: fmt-check lint test-msrv check deps audit package version-check replay spec corpus snippets docs-check wheel-check browser wasm-check widgets consumers

# ─── Run ────────────────────────────────────────────────────────────────────

# Run any Rust example with arguments, e.g. `just run counter --headless`.
[group('run')]
run example *args:
    cargo run --locked -p termite-tui --example {{ example }} -- {{ args }}

# The widget gallery (F1–F5 switch pages, Escape exits).
[group('run')]
gallery *args:
    cargo run --locked -p termite-tui --example gallery -- {{ args }}

# The interactive counter.
[group('run')]
counter *args:
    cargo run --locked -p termite-tui --example counter -- {{ args }}

# The native dashboard.
[group('run')]
dashboard *args:
    cargo run --locked -p termite-tui --example dashboard -- {{ args }}

# The workspace with command palette and help (Ctrl+K, Ctrl+H).
[group('run')]
workspace:
    cargo run --locked -p termite-tui --example workspace

# An Array 07 showcase scene: notes, signals, controls, editor, split, explore or markets.
[group('run')]
showcase scene="notes" *args:
    cargo run --locked -p termite-tui --example showcase -- {{ scene }} {{ args }}

# The immediate-mode demo (`--retained` runs the same screen built with the retained API).
[group('run')]
immediate-demo *args:
    cargo run --locked -p termite-tui --example immediate_demo -- {{ args }}

# The Tokio dashboard whose tasks post responses from a loopback TCP server to a live chart.
[group('run')]
async-dashboard *args:
    cargo run --locked -p termite-tui --features tokio --example async_dashboard -- {{ args }}

# An example app: launcher, requests, monitor, system_monitor, calculator, plots or live.
[group('run')]
app name="calculator" *args:
    cargo run --locked -p termite-tui --example {{ name }} -- {{ args }}

# A Python application-layer example: app_counter, app_todo, app_stopwatch, app_markdown_browser, ...
[group('run')]
python-app name="app_counter" *args:
    cargo build --locked -p termite-tui-ffi
    TERMITE_LIBRARY="{{ ffi_lib }}" PYTHONPATH=bindings/python python3 examples/python/{{ name }}.py {{ args }}

# The same session served to Chromium (prints the URL to open).
[group('run')]
web *args:
    cargo run --locked -p termite-tui --features browser --example browser -- {{ args }}

# The quick-start counter in one language: rust, python, go, c, cpp or lua.
[group('run')]
quickstart lang="rust": (_quickstart-build lang)
    #!/usr/bin/env bash
    set -euo pipefail
    case "{{ lang }}" in
        rust)   cargo run --locked -p termite-tui --example quickstart ;;
        python) TERMITE_LIBRARY="{{ ffi_lib }}" PYTHONPATH=bindings/python python3 examples/python/quickstart.py ;;
        go)     cd bindings/go && CGO_CFLAGS="-I{{ justfile_directory() }}/crates/termite-ffi/include" \
                    CGO_LDFLAGS="-L{{ justfile_directory() }}/target/debug -Wl,-rpath,{{ justfile_directory() }}/target/debug" \
                    "{{ go }}" run ./examples/quickstart ;;
        c)      target/debug/c-quickstart ;;
        cpp)    target/debug/cpp-quickstart ;;
        lua)    LUA_CPATH='target/debug/?.so' "{{ lua }}" examples/lua/quickstart.lua ;;
        *)      echo "unknown language '{{ lang }}': use rust, python, go, c, cpp or lua" >&2; exit 2 ;;
    esac

[private]
_quickstart-build lang:
    #!/usr/bin/env bash
    set -euo pipefail
    [ "{{ lang }}" = rust ] && exit 0
    cargo build --locked -p termite-tui-ffi
    rpath="-Wl,-rpath,{{ justfile_directory() }}/target/debug"
    case "{{ lang }}" in
        c)   cc -std=c11 -I crates/termite-ffi/include examples/c/quickstart.c \
                 -L target/debug -ltermite_ffi "$rpath" -o target/debug/c-quickstart ;;
        cpp) c++ -std=c++20 -I crates/termite-ffi/include -I bindings/cpp examples/cpp/quickstart.cpp \
                 -L target/debug -ltermite_ffi "$rpath" -o target/debug/cpp-quickstart ;;
        lua) cc -std=c11 -shared -fPIC -I crates/termite-ffi/include $(pkg-config --cflags "{{ lua_pkg }}") \
                 bindings/lua/termite.c $(pkg-config --libs "{{ lua_pkg }}") -L target/debug -ltermite_ffi \
                 "$rpath" -o target/debug/termite.so ;;
    esac

# ─── Debug ──────────────────────────────────────────────────────────────────

# Run an example with full backtraces, e.g. `just debug gallery`.
[group('debug')]
debug example *args:
    RUST_BACKTRACE=full cargo run --locked -p termite-tui --example {{ example }} -- {{ args }}

# Start an example under lldb (or gdb on Linux).
[group('debug')]
lldb example *args:
    cargo build --locked -p termite-tui --example {{ example }}
    {{ if os() == "macos" { "lldb --" } else { "gdb --args" } }} target/debug/examples/{{ example }} {{ args }}

# Run an example headless where it supports `--headless` and print events and frames.
[group('debug')]
headless example="counter":
    cargo run --locked -p termite-tui --example {{ example }} -- --headless

# Pipe a scene-protocol fixture through the native replay host and print the raw replies.
[group('debug')]
replies fixture:
    cargo build --locked -p termite-tui --example dashboard_replay
    python3 -c 'import json,sys; [print(json.dumps(json.loads(l)["request"])) for l in open(sys.argv[1])]' \
        tests/fixtures/{{ fixture }}.ndjson | target/debug/examples/dashboard_replay

# Export a showcase scene or app frame as SVG, e.g. `just svg showcase editor` or `just svg monitor`.
[group('debug')]
svg example scene="":
    cargo run --quiet --locked -p termite-tui --example {{ example }} -- {{ scene }} --svg

# ─── Docs ───────────────────────────────────────────────────────────────────

# Re-render every README screenshot that comes from an SVG export.
[group('docs')]
screenshots:
    #!/usr/bin/env bash
    set -euo pipefail
    cargo build --quiet --locked -p termite-tui --example showcase --example launcher \
        --example requests --example monitor --example calculator --example live \
        --example tutorial_1 --example tutorial_2 --example tutorial_3 --example tutorial_4 \
        --example image_viewer --example plots --example chart_axes --example system_monitor
    out=$(mktemp -d)
    render() { NODE_PATH="{{ node_path }}" node tests/render_screenshot.cjs "$1" "docs/screenshots/$2.png"; echo "docs/screenshots/$2.png"; }
    for scene in notes signals controls editor split explore markets; do
        target/debug/examples/showcase "$scene" --svg > "$out/$scene.svg"
        render "$out/$scene.svg" "showcase-$scene"
    done
    for app in launcher requests monitor calculator plots live; do
        target/debug/examples/$app --svg > "$out/$app.svg"
        render "$out/$app.svg" "app-$app"
    done
    target/debug/examples/image_viewer --svg > "$out/image-viewer.svg"
    render "$out/image-viewer.svg" "app-image-viewer"
    target/debug/examples/chart_axes --svg > "$out/chart-axes.svg"
    render "$out/chart-axes.svg" "app-chart-axes"
    target/debug/examples/system_monitor --svg > "$out/system-monitor.svg"
    render "$out/system-monitor.svg" "app-system-monitor"
    for step in 1 2 3 4; do
        target/debug/examples/tutorial_$step --svg > "$out/tutorial-$step.svg"
        render "$out/tutorial-$step.svg" "tutorial-$step"
    done
    git status --short docs/screenshots

# Build the website with the API docs (and the live demos once `just wasm` built them) into _site.
[group('docs')]
site *args:
    #!/usr/bin/env bash
    set -euo pipefail
    cargo doc --locked -p termite-tui -p termite-render --no-deps
    target="$(cargo metadata --format-version 1 --no-deps | python3 -c 'import json, sys; print(json.load(sys.stdin)["target_directory"])')"
    wasm="$target/wasm32-unknown-unknown/wasm/termite_web.wasm"
    GO={{ go }} python3 site/build.py --api "$target/doc" $([ -f "$wasm" ] && echo --wasm "$wasm") {{ args }}

# Build the website without the Rust docs, then check the API references and drive the search in Chromium.
[group('docs')]
site-check:
    #!/usr/bin/env bash
    set -euo pipefail
    out=$(mktemp -d)
    trap 'rm -rf "$out"' EXIT
    GO={{ go }} python3 site/build.py --out "$out"
    GO={{ go }} python3 tests/verify_site.py "$out"
    NODE_PATH={{ node_path }} node tests/verify_site_search.cjs "$out" --chromium-single-process

# Build the website and serve it at http://localhost:8000/termite/, with the live demos once built.
[group('docs')]
site-serve port="8000": (site "--serve" "--port" port)
