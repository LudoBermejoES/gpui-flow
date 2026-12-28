#!/usr/bin/env bash
# The full gate. The integrator runs it after each merge.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --no-fail-fast
openspec validate --all
