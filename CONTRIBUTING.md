<!-- SPDX-License-Identifier: MPL-2.0 -->
# Contributing

Install [rustup](https://rustup.rs/) from its official site. `rustup` selects the exact toolchain from `rust-toolchain.toml`; `cargo` is Rust's package manager and build tool. A workspace groups three crates (packages): reusable `mailscalpel-core`, `mailscalpel-cli`, and `mailscalpel-gui`. `Cargo.lock` pins resolved dependency versions across machines and is committed with the workspace. Cargo features enable optional dependency code; the GUI chooses eframe's Glow renderer and desktop window features explicitly.

From the repository root run:

```text
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo test --workspace --all-features --locked
cargo build --workspace --release --locked
cargo build --workspace --profile compact --locked
python -m unittest discover -s scripts -p 'test_*.py'
```

`--locked` fails if `Cargo.lock` is absent or stale. On POSIX shells and PowerShell these Cargo commands are the same. On Windows launch `target\release\mailscalpel.exe` or `mailscalpel-cli.exe`; on POSIX launch `target/release/mailscalpel` or `mailscalpel-cli`. Use `cargo run -p mailscalpel-gui` for the window. Do not use real accounts or secrets in tests or issue reports.

Changes should be small and reviewable. Work on a branch, push from any device, inspect the three native CI jobs, and download the unsigned ZIP for your OS from the workflow run's **Artifacts** section. Successful main-branch validation automatically builds compact development artifacts; the manual workflow builds both profiles. A version tag triggers the GitHub Releases workflow, so do not push a release tag until the owner approves it. The repository owner controls branch protection and merging. Contributors license project-owned changes under MPL-2.0; no CLA is currently required.
