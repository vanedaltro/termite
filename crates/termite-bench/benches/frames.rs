//! The criterion frame benchmarks: `cargo bench -p termite-bench`.
//!
//! Each benchmark times one frame of a scenario from `termite_bench`
//! (`group/COLUMNSxROWS`). Before timing, each prints the allocations and
//! terminal bytes of its median frame, which criterion cannot measure.
//! `cargo test --all-targets` runs every frame once as a smoke test.
//!
//! The defaults (1 s warm-up, 3 s measurement, 40 samples) suit CI; the
//! usual criterion flags such as `--measurement-time` override them.

use std::time::Duration;

use criterion::{Criterion, criterion_group, criterion_main};
use termite_bench::{CountingAllocator, measure, scenarios};

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

fn frames(c: &mut Criterion) {
    // `cargo bench` passes `--bench`; `cargo test` runs each frame once without it.
    let benchmarking = std::env::args().any(|argument| argument == "--bench");
    for scenario in scenarios() {
        let mut group = c.benchmark_group(scenario.name);
        if let Some(result) = benchmarking.then(|| measure(&scenario, 20).ok()).flatten() {
            eprintln!(
                "{}: {} allocations ({} bytes) and {} terminal bytes per frame",
                result.id, result.allocations, result.allocated_bytes, result.terminal_bytes
            );
        }
        let mut workload = scenario.build().expect("scenario builds");
        group.bench_function(scenario.size_label(), |bench| {
            bench.iter(|| workload.frame().expect("frame draws"))
        });
        group.finish();
    }
}

criterion_group! {
    name = benches;
    config = Criterion::default()
        .warm_up_time(Duration::from_secs(1))
        .measurement_time(Duration::from_secs(3))
        .sample_size(40);
    targets = frames
}
criterion_main!(benches);
