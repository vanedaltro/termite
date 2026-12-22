#!/usr/bin/env bash
# Checks the exception in fuzz/lsan.supp from both sides: its input passes with
# the exception, and is still reported as a leak without it. The second half
# proves that leaks fail the fuzz jobs, and fails once upstream fixes this one.
# Linux only (macOS arm64 has no LeakSanitizer); run after setup-sanitizers.sh.
set -euo pipefail
cd "$(dirname "$0")"

function=tree_sitter_sql_external_scanner_scan
input=regressions/syntax/leak-sql-repeated-dollar-tag
run=(cargo "+${FUZZ_TOOLCHAIN:-nightly}" fuzz run syntax "$input" -- -runs=1 -rss_limit_mb=4096)

"${run[@]}"

log="$(mktemp)"
if LSAN_OPTIONS=symbolize=1 "${run[@]}" >"$log" 2>&1; then
    echo "$input no longer leaks: remove $function from fuzz/lsan.supp" >&2
    exit 1
fi
if ! grep -q 'LeakSanitizer: detected memory leaks' "$log" || ! grep -q "$function" "$log"; then
    cat "$log"
    echo "$input failed for another reason than the known leak" >&2
    exit 1
fi
echo "the known leak is reported without the exception and ignored with it"
