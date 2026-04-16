# Eurypha

Eurypha is an open-source sensor-assisted subjective refraction platform.

This repository is organized as a Cargo workspace with:

- `crates/eurypha-*` for reusable Rust libraries
- `apps/eurypha-*` for end-user applications and thin adapters
- `docs/` for draft and working architecture documents
- `book/` for mdBook-based project documentation
- `design/adr/` for architecture decision records

## macOS MVP

The current MVP covers the shortest viable baseline-acuity + far-point loop with a Tauri desktop shell on macOS.

Recommended macOS path:

1. `bash scripts/bootstrap-web-toolchain.sh`
2. `bash scripts/smoke-macos.sh`
3. `cargo run -p eurypha-cli -- analyze fixtures/smoke/baseline-far-point-ok-trial-log.json`
4. `cargo run -p eurypha-web-lab`

Fixtures:

- `fixtures/smoke/baseline-far-point-ok-trial-log.json` is the positive demo path and should produce `status = ok`.
- `fixtures/smoke/baseline-far-point-trial-log.json` remains as an indeterminate QC example with a wide credible interval.

Stable entry points:

- `cargo run -p eurypha-cli -- analyze <trial-log.json>`
- `cargo run -p eurypha-cli -- smoke-demo`
- `cargo run -p eurypha-web-lab`
- `cargo run -p eurypha-web-lab -- smoke`
