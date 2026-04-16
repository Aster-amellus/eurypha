#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT_DIR"

export CARGO_HOME="$ROOT_DIR/.cargo-home"
export PATH="$CARGO_HOME/bin:$PATH"
export GIT_CONFIG_GLOBAL=/dev/null
export CARGO_NET_GIT_FETCH_WITH_CLI=true
export CARGO_NET_OFFLINE=true
unset http_proxy
unset https_proxy
unset HTTP_PROXY
unset HTTPS_PROXY

if ! rustup target list --installed | grep -q '^wasm32-unknown-unknown$'; then
  echo "missing wasm32-unknown-unknown target; run bash scripts/bootstrap-web-toolchain.sh first" >&2
  exit 1
fi

if ! command -v wasm-bindgen >/dev/null 2>&1; then
  echo "missing wasm-bindgen; run bash scripts/bootstrap-web-toolchain.sh first" >&2
  exit 1
fi

cargo test --workspace
cargo run -p eurypha-cli -- smoke-demo
cargo run -p eurypha-web-lab -- smoke
