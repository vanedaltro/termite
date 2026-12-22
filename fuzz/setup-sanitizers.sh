#!/usr/bin/env bash
# Sets up sanitizer reports for the fuzz jobs in CI: finds llvm-symbolizer, so
# stacks name functions, and applies fuzz/lsan.supp, which needs those names.
set -euo pipefail

# Rust's llvm-tools component has no llvm-symbolizer; use the runner's LLVM,
# installing it if the image has none.
symbolizer="$(ls /usr/lib/llvm-*/bin/llvm-symbolizer 2>/dev/null | sort -V | tail -n 1 || true)"
if [ -z "$symbolizer" ]; then
    sudo rm -f /etc/apt/sources.list.d/microsoft-prod.* && sudo apt-get update -q && sudo apt-get install -y -q llvm
    symbolizer="$(command -v llvm-symbolizer)"
fi
"$symbolizer" --version

# ASan and LSan (which runs inside ASan) read these.
{
    echo "ASAN_SYMBOLIZER_PATH=$symbolizer"
    echo "LSAN_SYMBOLIZER_PATH=$symbolizer"
    echo "ASAN_OPTIONS=symbolize=1"
    echo "LSAN_OPTIONS=symbolize=1:suppressions=$PWD/fuzz/lsan.supp"
} >> "$GITHUB_ENV"
