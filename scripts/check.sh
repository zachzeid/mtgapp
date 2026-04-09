#!/usr/bin/env bash
set -euo pipefail

echo "=== Format check ==="
cargo fmt --all -- --check

echo "=== Clippy ==="
cargo clippy --all-targets --all-features -- -D warnings

echo "=== Tests ==="
cargo test --all

echo "=== Dependency audit ==="
if command -v cargo-deny &> /dev/null; then
    cargo deny check
else
    echo "cargo-deny not installed, skipping. Install with: cargo install cargo-deny"
fi

echo "=== All checks passed ==="
