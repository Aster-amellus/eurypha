#!/usr/bin/env bash
set -euo pipefail

unset http_proxy
unset https_proxy
unset HTTP_PROXY
unset HTTPS_PROXY

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT_DIR"

export CARGO_HOME="$ROOT_DIR/.cargo-home"
export PATH="$CARGO_HOME/bin:$PATH"
export GIT_CONFIG_GLOBAL=/dev/null
export CARGO_NET_GIT_FETCH_WITH_CLI=true

if ! rustup target list --installed | grep -q '^wasm32-unknown-unknown$'; then
  rustup target add wasm32-unknown-unknown
fi

if ! command -v wasm-bindgen >/dev/null 2>&1; then
  cargo install wasm-bindgen-cli --version 0.2.100 --locked
fi

cargo fetch

rustup target list --installed | grep '^wasm32-unknown-unknown$'
wasm-bindgen --version
