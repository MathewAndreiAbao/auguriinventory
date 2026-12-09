#!/usr/bin/env bash
set -euo pipefail

if ! command -v rustup >/dev/null; then
  curl --proto '=https' --tlsv1.2 -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal
  export PATH="$HOME/.cargo/bin:$PATH"
fi

rustup target add wasm32-unknown-unknown
if ! command -v trunk >/dev/null; then
  cargo install trunk --version 0.21.14 --locked
fi
cd crates/web
trunk build --release
