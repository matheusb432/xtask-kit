#!/bin/sh
# Optional rustup installer for hosts without Cargo.
set -eu

if command -v cargo >/dev/null 2>&1; then
    exit 0
fi

echo "installing Rust toolchain via rustup..." >&2
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
