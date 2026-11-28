<!-- SPDX-License-Identifier: MPL-2.0 -->
# Mailbox Toolkit

P0.0 desktop and command-line scaffold for a read-only mailbox toolbox. The name is provisional. This build does not connect to mail servers, inspect mail, save credentials, or modify mailboxes.

## Run locally

Install the pinned Rust toolchain with [rustup](https://rustup.rs/) and use a desktop with a supported graphics stack. From the repository root:

```text
cargo run -p mailbox-cli -- --help
cargo run -p mailbox-cli
cargo run -p mailbox-gui
```

`cargo build --workspace --release --locked` produces the two executables in `target/release/`. On Windows, executable names end in `.exe`. A GUI launch needs a desktop session; CI compilation alone cannot prove that it opens on a physical machine.

For the size-oriented build, run `cargo build --workspace --profile compact --locked`; its executables are in `target/compact/`. The standard release uses thin LTO, while compact uses fat LTO and one codegen unit. Both strip symbols. See [the P0 benchmark record](docs/BENCHMARKS.md) before choosing a distribution profile.

The manual **Build unsigned artifacts** workflow produces standard and compact downloads for each supported CI target. Each download includes a product ZIP, its SHA-256 checksum and a JSON footprint report. The profiles are being compared; no distribution default has been selected.

## P0 limits

The GUI and CLI start disconnected. Private sessions and portable data are planned for later P0 milestones. No app-managed mail or credential files exist yet. Later private mode cannot prevent traces in OS swap, crash dumps, antivirus, filesystem metadata, external viewers, or server logs. Explicit exports will be user-owned.

This project is licensed under MPL-2.0; see [LICENSE](LICENSE). Third-party dependencies retain their own licences.
