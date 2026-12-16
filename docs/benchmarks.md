# Benchmarks

Termite has two kinds of benchmark. The **frame benchmarks** measure
Termite's own work per frame in fine detail and guard against regressions
in CI. The **comparison** runs the same small apps written for Ratatui,
Termite and Textual and measures them all the same way from outside the
process. This page gives the method for both, the results from one machine,
and an honest account of where Termite is slower.

## Termite frame benchmarks

The [`termite-bench`](../crates/termite-bench) crate (not published) builds
each scenario as a headless session at a fixed size. One frame changes the
app state the way a real app does and then draws:

| Scenario | One frame |
| --- | --- |
| `full_redraw_monitor` | Rebuild the whole [system monitor](../crates/termite/examples/system_monitor.rs) scene and draw it, at 120x40 and 300x100 |
| `full_redraw_gallery` | Rebuild the whole [widget gallery](../crates/termite/examples/gallery.rs) scene and draw it, at 120x40 and 300x100 |
| `label_update` | Change the system monitor's uptime label and draw |
| `table_scroll_100k` | Move the cursor of a 100,000-row, four-column table down one row, which scrolls it, and draw |
| `log_scroll_100k` | Scroll a 100,000-line log by one line and draw |
| `chart_push_1` | Push 1 point into a live line chart that keeps 10,000 points, and draw |
| `chart_push_1000` | Push 1,000 points into the same chart, and draw |
| `stylesheet_500_rules` | Replace a 500-rule stylesheet (ID, descendant, class and state selectors) over 200 labels, and draw |
| `scene_json_submit` | Submit a dashboard scene (heading, 20 labels, a 200-row table, a 120-point chart) as protocol JSON, as the C, C++, Python, Go and Lua bindings do, and draw |
| `text_ascii_wrap` | Replace 64 KiB of ASCII prose in a word-wrapped text node and draw it at 80x24 (every cluster goes through segmentation and wrapping) |
| `text_mixed_wrap` | The same with 64 KiB of the [mixed-script corpus](../tests/fixtures/text-corpus/README.md) lines |
| `editor_type_ascii` | Type one ASCII character into a focused document editor and draw, 1,000 characters per editor |
| `editor_type_cjk` | The same with CJK characters |
| `emoji_label_update` | Change 20 labels that mix emoji sequences, flags, CJK and ASCII, and draw |
| `text_bidi_label` | Change 20 labels of Hebrew and Arabic with numbers, Latin runs and brackets in a session that reorders [bidirectional text](text-handling.md#bidirectional-text), and draw (reported, not gated) |

Three numbers are reported per scenario:

- **Frame time:** the median time of one frame. `criterion` measures it
  with warm-up, 40 samples and confidence intervals.
- **Allocations:** heap allocation calls (reallocations included) and the
  bytes requested in the median frame, counted by a global allocator that
  wraps the system allocator.
- **Terminal bytes:** what a live fullscreen session would write for the
  frame. [`termite::testing::terminal_update`](testing.md#count-the-bytes-a-frame-writes)
  runs the live adapter's own cell diff and escape-sequence writer into a
  buffer. Full redraws are counted against an erased screen, and every other
  scenario against the previous frame.

```sh
just bench                 # criterion: cargo bench -p termite-bench
just bench label_update    # one group
just bench-report          # all three numbers as a Markdown table
just bench-report --json   # one JSON object per scenario
```

`cargo test --workspace --all-targets` also runs every scenario once, and
[the scenario tests](../crates/termite-bench/tests/scenarios.rs) check that
each one measures what its name says. For example, a label update must write
less than a twentieth of a full redraw, and a scroll must change every
visible row.

### Results

These were measured on an Apple M2 (8 cores, 24 GiB) with macOS 26.7 and
Rust 1.99.1, release profile, at Termite 0.3.0 plus this change
(`just bench-report`, 200 frames per scenario). Other builds were running on
the machine at the same time, so treat the times as roughly ±20%. The
allocation and byte counts are exact and repeat on every run.

| Scenario | Size | Median frame | Allocations/frame | Allocated/frame | Terminal bytes/frame |
| --- | --- | ---: | ---: | ---: | ---: |
| `full_redraw_monitor` | 120x40 | 2.1 ms | 25,781 | 1,780 KiB | 29,867 |
| `full_redraw_monitor` | 300x100 | 6.3 ms | 96,344 | 4,880 KiB | 81,816 |
| `full_redraw_gallery` | 120x40 | 0.23 ms | 6,363 | 395 KiB | 1,106 |
| `full_redraw_gallery` | 300x100 | 0.72 ms | 32,107 | 1,502 KiB | 1,646 |
| `label_update` | 120x40 | 2.7 ms | 25,565 | 1,708 KiB | 52 |
| `table_scroll_100k` | 120x40 | 1.1 ms | 17,495 | 819 KiB | 1,619 |
| `log_scroll_100k` | 120x40 | 0.72 ms | 12,850 | 765 KiB | 1,051 |
| `chart_push_1` | 120x40 | 4.8 ms | 39,484 | 3,680 KiB | 2,275 |
| `chart_push_1000` | 120x40 | 4.4 ms | 39,489 | 3,680 KiB | 15,545 |
| `stylesheet_500_rules` | 120x40 | 9.1 ms | 155,524 | 1,526 KiB | 16,349 |
| `scene_json_submit` | 120x40 | 0.78 ms | 14,131 | 1,388 KiB | 31 |

The gallery's first page is mostly blank, and blank cells on an erased screen
cost nothing, so its full redraw writes few bytes.

### Where Termite is slow, and why

- **A small change costs as much CPU as a full redraw.** `label_update`
  takes as long and allocates as much as `full_redraw_monitor`, even though
  it writes 52 bytes instead of 29,867. Termite repaints every node of the
  scene into a fresh frame on every change and only then diffs that frame
  against the previous one. The diff keeps the terminal output small, but
  the paint is not incremental: there is no damage tracking that would
  limit repainting to the nodes that changed. A paint-only change reuses the
  layout, but a text change can change the layout too. Damage-limited
  repainting is the main open performance task.
- **Charts repaint every point.** Both chart pushes cost about the same
  (4–5 ms), because every frame rasterizes all 10,000 points into braille
  cells. The push itself is cheap. Caching the rasterized part of the series
  that did not move, or downsampling to the chart's resolution before
  rasterizing, would remove most of this cost.
- **Stylesheets resolve rule by rule.** Swapping a 500-rule stylesheet over
  200 labels takes 9 ms and 155,000 allocations. Selector matching tries each
  rule against each node and allocates while it builds the computed style.
  An index of rules by ID, class and type, and fewer temporary allocations,
  would help large stylesheets.
- **Allocation counts are high in general.** A frame of the 120x40 monitor
  makes about 26,000 allocations. Much of that is per-cell `String` symbols
  and per-frame vectors. The terminal output is not affected, but memory
  traffic is.

These costs matter little at 120x40, where every frame stays well under the
16 ms of a 60 Hz display. At 300x100 with a live chart they start to show.

### Text benchmarks

The five text scenarios were added before the Unicode width core
(Milestone 10, text package A) so that change could be compared with the
code before it. The comparison below used the gate's own procedure on the
same Apple M2 (macOS 26, Rust 1.99.1, release profile): three interleaved
rounds of `frames --bench`, one binary built before the width core (with
the text benchmarks) and one after, compared by
`tests/verify_benchmarks.py`. Other builds were running on the machine, so
single rounds moved by up to ±50%; the medians are what the gate judges.

| Scenario | Before | After | Median change | Allocations/frame | Terminal bytes/frame |
| --- | ---: | ---: | ---: | ---: | ---: |
| `text_ascii_wrap` (gated) | 2.01 ms | 1.27 ms | −37% | 6,961 | 30 |
| `text_mixed_wrap` | 1.19 ms | 1.36 ms | +16% | 3,970 | 30 |
| `editor_type_ascii` | 140 µs | 139 µs | 0% | 2,008 | 59 |
| `editor_type_cjk` | 176 µs | 189 µs | +7% | 2,022 | 61 |
| `emoji_label_update` | 188 µs | 200 µs | +6% | 5,594 | 1,096 |

The ASCII fast path in cluster segmentation makes plain text cheaper. Mixed
scripts stay within the design's budget of 1.3 times the earlier cost per
cluster (they are reported, not gated). Every gated frame benchmark stayed
within the 15% gate; `log_scroll_100k` showed +12.6% in that run and −9% to
−57% in three further rounds of that benchmark alone, which is runner noise.
Allocation counts and terminal bytes did not change. With the default text
width the terminal bytes are identical; a non-default setting adds at most
12 bytes per emoji, flag, conjoining-jamo, Indic or ambiguous cluster for
cursor re-synchronisation.

### The regression gate

The [Performance workflow](../.github/workflows/perf.yml) runs on every
pull request:

1. It builds the `frames` bench binary of the change and, in a worktree of
   the base branch, the base branch's binary.
2. It runs three rounds of base then change on the same runner. Each round
   saves named criterion baselines (`main-1`, `pr-1`, ...).
3. [`tests/verify_benchmarks.py`](../tests/verify_benchmarks.py) takes each
   benchmark's median per round and fails the job when a **gated** benchmark
   is more than **15%** slower in the median of the rounds **and** more than
   7.5% slower in every round.

Noise on shared runners is the main problem. On a busy machine, two runs of
the same commit differed by up to 45% in single benchmarks. The gate
handles it in three ways. Both sides run on the same runner, interleaved,
so slow drift affects both alike. One round that disagrees cannot fail the
job. And only the seven steadiest scenarios are gated: the 120x40 redraws, the
label update, both 100,000-row scrolls, the scene JSON submit and the
64 KiB ASCII text wrap. The
others are printed but never fail the job. When the gate was tried locally
with a deliberate slowdown in `label_update`, it failed that benchmark
(+35% to +49% in every round) and passed all the untouched ones.
On GitHub's `ubuntu-24.04` runners, two runs that measured the change
against itself (an A/A check while this gate was added) stayed within 2% for
every benchmark, gated or not, so 15% leaves a wide margin for runner noise.

Run the same procedure locally with two bench binaries:

```sh
export CRITERION_HOME=/tmp/criterion
for round in 1 2 3; do
  ./frames-main --bench --save-baseline main-$round
  ./frames-pr --bench --save-baseline pr-$round
done
python3 tests/verify_benchmarks.py --criterion "$CRITERION_HOME" \
  --round main-1:pr-1 --round main-2:pr-2 --round main-3:pr-3
```

`python3 tests/verify_benchmarks.py --self-test` checks the gate's decisions
on synthetic results.

## Comparison with Ratatui and Textual

### The apps

[`benchmarks/compare`](../benchmarks/compare) has three apps, each written
fresh for four stacks with that stack's usual widgets:

- **dashboard:** three labels (steps, last value, maximum), a bordered
  200-row table (ID, host, value) and a bordered four-row sparkline of the
  last 60 values. Each `n` key advances one step. It changes the value in
  one table row, pushes the value to the sparkline and updates the three
  labels.
- **log:** 10,000 generated lines filling the screen. Each `j` key scrolls
  down one line.
- **counter:** a `Count: N` label and a hint. Each `+` key increments it.

| Stack | Code | Widgets |
| --- | --- | --- |
| Ratatui 0.30.2 (Crossterm backend) | [`ratatui/src/main.rs`](../benchmarks/compare/ratatui/src/main.rs) | `Table`, `Sparkline`, `Paragraph`; the log builds only the visible lines each frame |
| Termite, Rust (the checkout; results below at 0.3.0) | [`termite/src/main.rs`](../benchmarks/compare/termite/src/main.rs) | `Table`, `Sparkline`, `LogView`, labels; the dashboard resubmits its scene each step, the counter updates its label in place |
| Termite, Python app layer (the checkout; results below at 0.3.0) | [`termite-python/apps.py`](../benchmarks/compare/termite-python/apps.py) | `DataTable`, `Sparkline`, `Log`, `Label` |
| Textual 8.2.8 | [`textual/apps.py`](../benchmarks/compare/textual/apps.py) | `DataTable`, `Sparkline`, `Log`, `Label` |

Textual has no built-in line chart, so all four dashboards use a sparkline.
The two Python versions match line for line where the APIs agree.

The Ratatui and Termite Rust apps are separate Cargo projects with an empty
`[workspace]` table and their own lockfiles, and the root workspace excludes
`benchmarks/`. Ratatui never enters Termite's dependency graph, and
[`tests/verify_dependency_profiles.py`](../tests/verify_dependency_profiles.py)
still passes. Textual is pinned in
[`textual/requirements.txt`](../benchmarks/compare/textual/requirements.txt)
and installed into a virtual environment under the Cargo target directory.
Nothing downloaded is committed.

### The method

[`run.py`](../benchmarks/compare/run.py) starts each app with `pty.fork` in a
120x40 pseudo-terminal, with the size set before `exec`, `TERM=xterm-256color`
and `COLORTERM=truecolor`. It answers the cursor-position and
primary-attribute queries that frameworks send at startup. Then it:

1. Reads until the output has been quiet for 500 ms. **Startup** is the
   time from fork to the last byte of the first screen.
2. Sends one key per step, 100 steps. For each step it reads until the
   output has been quiet for 100 ms. **Time per frame** is the time from
   writing the key to the last byte before that silence. It covers input
   decoding, the update, rendering and writing, but not the silence itself.
   **Bytes per frame** is the output of the step.
3. Sends `q` and reaps the process with `wait4`. **Peak memory** is its
   `ru_maxrss`.

Each case runs three times. The table shows the medians over steps, then
over runs, and the 95th percentile of the steps. Nothing inside any framework
is instrumented: this is what a user at the terminal waits for. Frames
faster than the pseudo-terminal round trip (roughly 0.1–0.2 ms here) cannot
be told apart, so the frame benchmarks above are the tool for Termite's
internals.

To reproduce (Linux or macOS):

```sh
python3 benchmarks/compare/run.py --build      # cargo builds, Textual venv
python3 benchmarks/compare/run.py --markdown   # all apps; --apps, --frameworks, --steps, --repeat
python3 benchmarks/compare/run.py --json results.json
python3 benchmarks/compare/run.py --self-test  # the runner on a known test program
```

`just bench-compare` does the first two. The Performance workflow runs the
comparison on Ubuntu when started by hand with *compare* checked, and puts
the table in the run summary.

### Results

The same machine as above (Apple M2, 8 cores, 24 GiB, macOS 26.7), Rust
1.99.1, Python 3.13.5, Ratatui 0.30.2, Textual 8.2.8 and Termite 0.3.0 plus
this change, 120x40, 100 steps × 3 runs. Other builds were running at the
same time, which mostly widens the 95th percentiles.

| App | Stack | Startup | Median per frame | p95 per frame | Bytes per frame | Peak memory |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| dashboard | Ratatui | 8 ms | 0.64 ms | 0.96 ms | 102 | 3.2 MiB |
| dashboard | Termite (Rust) | 11 ms | 1.02 ms | 1.42 ms | 114 | 6.7 MiB |
| dashboard | Termite (Python) | 207 ms | 3.18 ms | 4.33 ms | 88 | 37.6 MiB |
| dashboard | Textual | 918 ms | 60.12 ms | 129.32 ms | 29,600 | 51.8 MiB |
| log | Ratatui | 17 ms | 0.49 ms | 0.65 ms | 1,401 | 3.6 MiB |
| log | Termite (Rust) | 40 ms | 1.36 ms | 17.41 ms | 1,399 | 8.4 MiB |
| log | Termite (Python) | 123 ms | 1.23 ms | 1.91 ms | 1,399 | 39.0 MiB |
| log | Textual | 334 ms | 6.91 ms | 9.78 ms | 13,398 | 44.4 MiB |
| counter | Ratatui | 8 ms | 0.21 ms | 0.28 ms | 32 | 2.5 MiB |
| counter | Termite (Rust) | 9 ms | 0.34 ms | 0.56 ms | 30 | 5.2 MiB |
| counter | Termite (Python) | 145 ms | 0.88 ms | 1.63 ms | 30 | 33.8 MiB |
| counter | Textual | 289 ms | 1.70 ms | 5.91 ms | 65 | 37.9 MiB |

### Reading the results

- **Ratatui is faster than Termite in every app**, by about 1.5x for the
  dashboard and counter and 2.8x for the log, and it uses about half the
  memory. Ratatui redraws an immediate-mode buffer that the app fills with
  exactly what is visible. Termite keeps a retained scene with layout,
  stylesheet resolution, focus and widget state, and repaints the whole
  scene on each change (see above). For the log, the Ratatui app formats
  only the 40 visible lines, while Termite's `LogView` keeps all 10,000
  styled entries and lays out the visible window from them. The extra
  memory is Termite's larger runtime and the retained scene.
- **Both write almost the same bytes.** Both diff cells against the previous
  frame, so terminal traffic is the same within a few percent.
- **Termite's Python layer runs close to the Rust apps.** Rendering happens
  in the Rust core, so the Python frame time is the Rust time plus about 1–2 ms
  of Python and protocol overhead. Its log is no slower than the Rust app's,
  within the noise of this run. Startup (120–210 ms) and memory (34–39 MiB)
  are mostly the Python interpreter and imports.
- **Textual is slower and writes more bytes.** It is 2–60x slower per
  frame and writes 2–260x more bytes for the same change. In the dashboard,
  updating one `DataTable` cell and the sparkline repaints the table's
  visible region, which is 29.6 KB a frame. Textual also schedules
  rendering on its own refresh cycle instead of right after the key, which
  shows in the 95th percentiles.
- **The Termite log has one slow outlier per run.** Its 95th percentile
  (17 ms) is far from its median. It did not show in the frame benchmarks
  (`log_scroll_100k`, 0.7 ms), and other processes were running on the
  machine, so it needs a run on an idle machine before it counts as a
  finding. It is recorded here instead of being left out.

### Known gaps found while writing the apps

- The Python `Log` widget had no scroll method when the apps were written.
  Since 0.6 the benchmark app scrolls with `Log.scroll_to`.
- Termite's Rust API has no call to change one table cell in place, so the
  Rust dashboard resubmits its scene each step. The Python `DataTable`
  offers `update_cell`.
- The comparison needs a Unix pseudo-terminal. Windows (ConPTY) is not
  covered.
