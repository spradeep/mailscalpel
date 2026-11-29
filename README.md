<!-- SPDX-License-Identifier: MPL-2.0 -->
# MailScalpel

MailScalpel is a **read-only technical prototype**. The GUI remains disconnected. The diagnostic CLI can connect to an IMAP server only when you explicitly run a command; it cannot change server state or save credentials. It is not a production mail tool.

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

## Diagnostic IMAP commands

Run these commands only with an account you choose to test. The CLI prompts on the terminal for the password; never include it in a command, script argument or shell history. Example host and username below are synthetic placeholders. TLS certificate and hostname verification are required. Port 993 uses implicit TLS; port 143 requires `--starttls`.

```text
mailscalpel-cli connect --host imap.example.test --username demo
mailscalpel-cli folders --host imap.example.test --username demo
mailscalpel-cli messages --host imap.example.test --username demo --folder INBOX --count 25
mailscalpel-cli headers --host imap.example.test --username demo --folder INBOX --uid 42
mailscalpel-cli connect --host imap.example.test --port 143 --starttls --username demo --app-password
```

The CLI uses `EXAMINE`, UID reads and `BODY.PEEK` for headers. It returns exit code 0 on success and 1 on a connection, authentication, parse or policy error. Server error text is not printed because it may contain mail data or credentials. The header command intentionally prints the selected header to the terminal. Password and app-password use the same IMAP LOGIN mechanism; OAuth login is not available. This diagnostic interface has no persistent account profiles, mail export command or GUI connection yet.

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

P0.1 added in-memory identities, read-only policy, session/path rules and synthetic protocol mocks to the shared core. P0.2 adds the first IMAP adapter and diagnostic CLI. POP3 networking, MIME decoding, automatic mail caches, persistent credentials and GUI mailbox access remain out of scope. No app-managed mail or credential files exist. Private mode cannot prevent traces in OS swap, crash dumps, antivirus, filesystem metadata, external viewers, or server logs. Explicit exports remain user-owned.

MailScalpel is licensed under MPL-2.0; see [LICENSE](LICENSE). Third-party dependencies retain their own licences, listed in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
