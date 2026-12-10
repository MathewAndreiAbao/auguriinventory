#!/usr/bin/env bash
set -euo pipefail

if ! command -v rustup >/dev/null; then
  curl --proto '=https' --tlsv1.2 -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal
  export PATH="$HOME/.cargo/bin:$PATH"
fi

rustup target add wasm32-unknown-unknown
trunk_version=0.21.14
if ! trunk --version >/dev/null 2>&1; then
  trunk_dir="$(mktemp -d)"
  trap 'rm -r -- "$trunk_dir"' EXIT
  asset="trunk-x86_64-unknown-linux-musl.tar.gz"
  if [[ "$(uname -s)" == Linux && "$(uname -m)" == x86_64 ]] &&
    curl --proto '=https' --tlsv1.2 -fsSL --retry 2 \
      "https://github.com/trunk-rs/trunk/releases/download/v${trunk_version}/$asset" \
      -o "$trunk_dir/$asset" &&
    tar -xzf "$trunk_dir/$asset" -C "$trunk_dir" trunk &&
    "$trunk_dir/trunk" --version; then
    export PATH="$trunk_dir:$PATH"
  else
    echo "Installing Trunk from source for this build environment"
    cargo install --root "$trunk_dir" trunk --version "$trunk_version" --locked
    export PATH="$trunk_dir/bin:$PATH"
  fi
fi
cd crates/web
trunk build --release
