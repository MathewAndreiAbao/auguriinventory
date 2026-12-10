#!/usr/bin/env bash
set -euo pipefail

if ! command -v rustup >/dev/null; then
  curl --proto '=https' --tlsv1.2 -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal
  export PATH="$HOME/.cargo/bin:$PATH"
fi

rustup target add wasm32-unknown-unknown
if ! command -v trunk >/dev/null; then
  trunk_version=0.21.14
  if [[ "$(uname -s)" == Linux && "$(uname -m)" == x86_64 ]]; then
    trunk_dir="$(mktemp -d)"
    trap 'rm -rf -- "$trunk_dir"' EXIT
    asset="trunk-x86_64-unknown-linux-gnu.tar.gz"
    curl --proto '=https' --tlsv1.2 -fsSL --retry 2 \
      "https://github.com/trunk-rs/trunk/releases/download/v${trunk_version}/$asset" \
      -o "$trunk_dir/$asset"
    tar -xzf "$trunk_dir/$asset" -C "$trunk_dir" trunk
    export PATH="$trunk_dir:$PATH"
  else
    cargo install trunk --version "$trunk_version" --locked
  fi
fi
cd crates/web
trunk build --release
