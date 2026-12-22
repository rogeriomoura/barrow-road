#!/bin/sh
# The gate every change passes: formatting, then clippy over every crate and
# target (warnings are denied in Cargo.toml, so any warning fails), then tests.
# Usage: scripts/check.sh [--quick]   (--quick skips the tests)
set -eu
cd "$(dirname "$0")/.."
cargo fmt --all -- --check
cargo clippy --release --all-targets --locked
if [ "${1:-}" != "--quick" ]; then
    cargo test --release --locked --no-fail-fast
fi
