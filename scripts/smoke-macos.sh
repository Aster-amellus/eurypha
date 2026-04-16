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

cargo test --workspace
cargo run -p eurypha-cli -- smoke-demo
cargo run -p eurypha-web-lab -- smoke
