# SigmaOS-uname — Current Working & Connection Status

## Component

- **Name:** SigmaOS-uname
- **Description:** uname(1)-compatible system information printer
- **Manifest:** `COMPONENT.toml`
- **Agent rules:** `AGENTS.md`

## Working status

- Implementation: Rust crate (`src/lib.rs` + `src/main.rs`), real working code — no stubs.
- Verification gates: `cargo build`, `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`.
- Tests: 12 AAA-pattern integration tests under `tests/`.
- Differential verification: 52/52 cases byte-identical (stdout+stderr+exit status) vs GNU coreutils `uname` 9.4 — all options, long-option abbreviations, ambiguity/unrecognized/invalid-option diagnostics, extra-operand locale quoting, --help/--version.

## Contract

- Provides: `uname`
- Depends on: —
- Interconnect hook: `tools-sigmaos.sh`
