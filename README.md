<!-- SPDX-License-Identifier: MPL-2.0 -->
# MailScalpel

MailScalpel is currently a **disconnected, read-only technical prototype**. It opens a small desktop window and offers CLI help; it cannot connect to a mailbox, inspect messages, save credentials, or change server state. It is not a production mail tool.

## Download and launch

The latest successful [compact development artifacts](https://github.com/spradeep/mailscalpel/actions/workflows/dev-artifacts.yml) contain builds for Linux x86_64, Windows x86_64, and macOS ARM64. Open a workflow run, download the artifact for your OS, and extract GitHub's outer ZIP. It contains a MailScalpel product ZIP, its `.sha256` checksum, and a JSON footprint report. Extract the product ZIP after verifying its checksum. The [manual artifact workflow](https://github.com/spradeep/mailscalpel/actions/workflows/artifacts.yml) also builds both standard and compact profiles.

On Linux, verify the product ZIP with `sha256sum -c mailscalpel-*.zip.sha256`; on macOS use `shasum -a 256 -c mailscalpel-*.zip.sha256`. In PowerShell, use `Get-FileHash .\mailscalpel-*.zip -Algorithm SHA256` and compare its value with the `.sha256` file.

| OS | GUI | CLI help |
| --- | --- | --- |
| Linux | `./mailscalpel` | `./mailscalpel-cli --help` |
| Windows | `mailscalpel.exe` | `mailscalpel-cli.exe --help` |
| macOS | `./mailscalpel` from Terminal | `./mailscalpel-cli --help` |

On Linux or macOS, extract with a tool that preserves executable permissions. If an extractor drops them, run `chmod +x mailscalpel mailscalpel-cli`. The Linux build depends on a compatible system graphics stack and glibc; see [benchmarks](docs/BENCHMARKS.md) for the measured symbol requirement. Windows GUI release builds do not open an extra console window.

The macOS artifact is an **unsigned, unnotarized command-line executable**, not a `.app` bundle. Gatekeeper may block it or show a warning. Review the downloaded archive and use your Mac's normal security controls if you choose to run it; signing, notarization and `.app` packaging are not part of P0.0. Physical Windows and macOS GUI launches have not yet been confirmed.

The current artifacts are development downloads retained for 14 days. The first proposed pre-release is `v0.0.1-alpha.1`; it has not been tagged or published.

## Build from source

Install the pinned Rust toolchain using [rustup](https://rustup.rs/), then run from a normal Git checkout:

```text
cargo test --workspace --locked
cargo build --workspace --release --locked
cargo build --workspace --profile compact --locked
cargo run -p mailscalpel-cli --locked -- --help
cargo run -p mailscalpel-gui --locked
```

The GUI executable is named `mailscalpel` (`mailscalpel.exe` on Windows); the CLI is `mailscalpel-cli`. Standard release uses thin LTO and compact uses fat LTO with one codegen unit. Both strip symbols. [Benchmarks](docs/BENCHMARKS.md) distinguish maintainer observations from exact CI file sizes; no distribution default has been selected.

## Project scope

P0.1 adds in-memory identities, read-only policy, session/path rules and synthetic protocol mocks to the shared core. The GUI and CLI do not expose mailbox operations yet. No app-managed mail or credential files exist. Actual private and portable user flows, and mail protocols, are later P0 work. Private mode cannot prevent traces in OS swap, crash dumps, antivirus, filesystem metadata, external viewers, or server logs. Explicit exports remain user-owned.

MailScalpel is licensed under MPL-2.0; see [LICENSE](LICENSE). Third-party dependencies retain their own licences, listed in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
