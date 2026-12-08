//! Print the median frame time, allocations and terminal bytes per frame of
//! every benchmark scenario.
//!
//! `cargo run --release -p termite-bench --bin frame-report -- [--frames N] [--json] [FILTER]`
//!
//! A FILTER keeps the scenarios whose ID contains it. `--json` prints one JSON
//! object per scenario instead of a Markdown table.

use termite_bench::{CountingAllocator, counting_allocator_installed, measure, scenarios};

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

fn main() -> Result<(), termite::Error> {
    let mut frames = 200;
    let mut json = false;
    let mut filter = None;
    let mut arguments = std::env::args().skip(1);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--frames" => {
                frames = arguments
                    .next()
                    .and_then(|value| value.parse().ok())
                    .expect("--frames takes a number");
            }
            "--json" => json = true,
            _ => filter = Some(argument),
        }
    }
    assert!(counting_allocator_installed());
    if !json {
        println!(
            "| Scenario | Size | Median frame | Allocations/frame | Allocated/frame | Terminal bytes/frame |"
        );
        println!("| --- | --- | ---: | ---: | ---: | ---: |");
    }
    for scenario in scenarios() {
        if filter
            .as_deref()
            .is_some_and(|filter| !scenario.id().contains(filter))
        {
            continue;
        }
        let result = measure(&scenario, frames)?;
        if json {
            println!(
                "{}",
                serde_json::json!({
                    "id": result.id,
                    "frames": result.frames,
                    "median_ns": result.median.as_nanos() as u64,
                    "allocations": result.allocations,
                    "allocated_bytes": result.allocated_bytes,
                    "terminal_bytes": result.terminal_bytes,
                })
            );
        } else {
            println!(
                "| `{}` | {} | {:.1} µs | {} | {:.1} KiB | {} |",
                scenario.name,
                scenario.size_label(),
                result.median.as_secs_f64() * 1e6,
                result.allocations,
                result.allocated_bytes as f64 / 1024.0,
                result.terminal_bytes,
            );
        }
    }
    Ok(())
}
