"""Fail when a gated criterion benchmark is slower than its main-branch baseline.

Compares saved criterion baselines of `cargo bench -p termite-bench`. Each
round is a pair: a baseline measured with the main branch's benchmark binary
and a candidate measured with the change's, run one after the other on the
same machine. CI runs three interleaved rounds (main, change, main, change,
main, change), so slow drift on a shared runner affects both sides alike.

A gated benchmark regresses when the median of its per-round slowdowns is
above the threshold (15% by default) AND every round shows it more than half
the threshold slower. One noisy round cannot fail the check, and neither can
a run where the two sides trade places. Every benchmark's change is printed;
benchmarks without a baseline (new ones) are reported and skipped.

  python3 tests/verify_benchmarks.py [--criterion DIR] [--threshold 0.15]
      [--round main-1:pr-1 --round main-2:pr-2 ...]
  python3 tests/verify_benchmarks.py --self-test

Without `--round` the single round is `main:pr`. docs/benchmarks.md describes
the whole procedure.
"""

import argparse
import json
import os
import statistics
import sys
import tempfile
from pathlib import Path

# The benchmarks stable enough to gate on: one frame takes about a
# millisecond or more and does the same work every time. The others (the
# 300x100 redraws, the chart pushes whose cost depends on where the window
# slides, the stylesheet swap) are reported only.
GATED = (
    "full_redraw_monitor/120x40",
    "full_redraw_gallery/120x40",
    "label_update/120x40",
    "table_scroll_100k/120x40",
    "log_scroll_100k/120x40",
    "scene_json_submit/120x40",
    "text_ascii_wrap/80x24",
)
DEFAULT_THRESHOLD = 0.15


def criterion_dir():
    home = os.environ.get("CRITERION_HOME")
    if home:
        return Path(home)
    target = os.environ.get("CARGO_TARGET_DIR") or Path(__file__).resolve().parents[1] / "target"
    return Path(target) / "criterion"


def median(path):
    """The median point estimate and its confidence interval, in nanoseconds."""
    estimate = json.loads(path.read_text())["median"]
    interval = estimate["confidence_interval"]
    return estimate["point_estimate"], interval["lower_bound"], interval["upper_bound"]


def benchmarks(root, name):
    """Map each benchmark ID (`group/function`) to its estimates under `name`."""
    found = {}
    for estimates in root.glob(f"*/*/{name}/estimates.json"):
        bench = estimates.parent.parent
        found[f"{bench.parent.name}/{bench.name}"] = estimates
    return found


def compare(root, rounds, threshold, gated=GATED):
    """Return (report lines, regressed IDs) for (baseline, candidate) rounds."""
    pairs = [(benchmarks(root, base), benchmarks(root, new)) for base, new in rounds]
    for (_, after), (_, name) in zip(pairs, rounds):
        if not after:
            raise SystemExit(f"no criterion results named {name!r} under {root}")
    ran = set().union(*(after for _, after in pairs))
    missing = [bench for bench in gated if bench not in ran]
    if missing:
        raise SystemExit(f"gated benchmarks did not run: {', '.join(missing)}")
    lines, regressed = [], []
    for bench in sorted(ran):
        gate = bench in gated
        ratios, times = [], []
        for before, after in pairs:
            if bench in before and bench in after:
                base, new = median(before[bench])[0], median(after[bench])[0]
                ratios.append(new / base)
                times.append((base, new))
        if not ratios:
            lines.append(f"  {bench}: new, no baseline" + (" (gated, skipped)" if gate else ""))
            continue
        change = statistics.median(ratios) - 1
        slower = change > threshold and min(ratios) - 1 > threshold / 2
        verdict = "REGRESSED" if slower and gate else ("slower, not gated" if slower else "ok")
        base, new = (statistics.median(side) for side in zip(*times))
        per_round = ", ".join(f"{ratio - 1:+.0%}" for ratio in ratios)
        lines.append(f"  {bench}: {base / 1e3:.1f} µs -> {new / 1e3:.1f} µs ({change:+.1%}; "
                     f"rounds {per_round}){' [gated]' if gate else ''} {verdict}")
        if slower and gate:
            regressed.append(bench)
    return lines, regressed


def write_estimates(root, bench, name, point):
    path = root / bench / name / "estimates.json"
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps({"median": {"point_estimate": point, "confidence_interval": {
        "confidence_level": 0.95, "lower_bound": point * 0.98, "upper_bound": point * 1.02}}}))


def self_test():
    with tempfile.TemporaryDirectory() as scratch:
        root = Path(scratch)
        gated = ("steady/a", "noisy/a", "slow/a", "fast/a", "drift/a")
        # Per benchmark: one (baseline, candidate) median per round.
        cases = {
            "steady/a": [(100, 105), (100, 104), (100, 106)],    # +5%: ok
            "noisy/a": [(100, 160), (100, 98), (100, 102)],      # one bad round: ok
            "slow/a": [(100, 130), (100, 126), (100, 135)],      # +30% every round
            "fast/a": [(100, 70), (100, 72), (100, 69)],         # faster: ok
            "drift/a": [(100, 125), (100, 130), (100, 104)],     # median +25%, one round +4%
            "ungated/a": [(100, 200), (100, 190), (100, 210)],   # slower but not gated
        }
        rounds = [(f"main-{index}", f"pr-{index}") for index in range(1, 4)]
        for bench, values in cases.items():
            for (base_name, new_name), (base, new) in zip(rounds, values):
                write_estimates(root, bench, base_name, base)
                write_estimates(root, bench, new_name, new)
        write_estimates(root, "fresh/a", "pr-1", 50)  # no baseline yet
        lines, regressed = compare(root, rounds, DEFAULT_THRESHOLD, gated)
        assert regressed == ["slow/a"], (regressed, lines)
        assert any("ungated/a" in line and "not gated" in line for line in lines), lines
        assert any("fresh/a: new" in line for line in lines), lines
        # A single round has nothing to outvote a noisy measurement.
        single, regressed = compare(root, rounds[:1], DEFAULT_THRESHOLD, gated)
        assert regressed == ["drift/a", "noisy/a", "slow/a"], (regressed, single)
        try:
            compare(root, rounds, DEFAULT_THRESHOLD, gated + ("absent/a",))
        except SystemExit as error:
            assert "absent/a" in str(error)
        else:
            raise AssertionError("a gated benchmark that did not run must fail")
    print("self-test passed")


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--criterion", type=Path, default=criterion_dir())
    parser.add_argument("--round", action="append", dest="rounds", metavar="BASELINE:CANDIDATE",
                        help="a pair of saved baselines; repeat for each round")
    parser.add_argument("--threshold", type=float, default=DEFAULT_THRESHOLD)
    parser.add_argument("--self-test", action="store_true")
    args = parser.parse_args()
    if args.self_test:
        self_test()
        return 0
    rounds = [tuple(pair.split(":", 1)) for pair in args.rounds or ["main:pr"]]
    lines, regressed = compare(args.criterion, rounds, args.threshold)
    print(f"criterion results over {len(rounds)} round(s) (gate: median slowdown above "
          f"{args.threshold:.0%}, every round above {args.threshold / 2:.1%})")
    print("\n".join(lines))
    if regressed:
        print(f"regressed: {', '.join(regressed)}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
