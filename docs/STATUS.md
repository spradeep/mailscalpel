<!-- SPDX-License-Identifier: MPL-2.0 -->
# Status — 2026-11-28

## P0.0 distribution footprint update in progress

The three-crate workspace, shared core startup identity, clap CLI, disconnected egui GUI, MPL-2.0 licence, documentation, pinned Rust 1.100.1 toolchain, `Cargo.lock`, native CI, and unsigned artifact workflow are in place. No mail networking, persistence, or remote mutation exists. The lockfile resolves 305 packages and matches the GitHub-generated blob hash `471da14`. The maintainer successfully launched the GUI outside the source tree and launched an earlier compact build on an Arch-based Linux desktop. Measured observations and limitations are in [BENCHMARKS.md](BENCHMARKS.md).

| Check | Result | Evidence |
| --- | --- | --- |
| Local formatting and manifest | PASS | `cargo fmt --all -- --check`; `cargo metadata --locked --offline --format-version 1 --no-deps`. |
| Local core unit test | PASS | `rustc --edition 2024 --test crates/mailbox-core/src/lib.rs` and test executable: 1 passed. |
| Local dependency checks | NOT RUN | Local Rust is 1.100.0 without rustup; crates.io DNS fails and eframe is not cached. `cargo test --workspace --locked --offline` stops before compilation at uncached clap 4.6.10. Clippy and release build stop at the same point. |
| Native CI | PASS | [Validation run](https://github.com/spradeep/mailscalpel/actions/runs/46172188600): Ubuntu 24.04 x64, Windows 2025 x64, macOS 15 arm64 all passed formatting, Clippy, workspace tests, all-feature tests, release build, and CLI help smoke check with `--locked`. |
| Dependency review | PASS | Same validation run: `cargo deny check advisories licenses sources` passed after explicit review of egui font licences OFL-1.1 and Ubuntu-font-1.0. A full redistribution notice inventory remains for public release. |
| Unsigned archives | PASS | [Artifact run](https://github.com/spradeep/mailscalpel/actions/runs/46172789456): Linux x64, Windows x64, macOS ARM64 jobs passed. Each package script checked expected archive members and ZIP CRC, wrote build metadata and a SHA-256 checksum, and uploaded an artifact. The artifacts expire after 14 days. |
| Physical GUI launches | PARTIAL | Maintainer confirmed standard and compact GUI launches on Arch-based Linux, including standalone execution outside the source repository. Windows and macOS launches remain untested. |
| Initial footprint observations | PARTIAL | Maintainer reported approximately 11 MB unstripped GUI, approximately 8.0 MB stripped GUI, RSS 83,744/81,528 KiB, and CPU samples 0.7%/0.4%. PSS, private memory, method, hardware, exact build flags and repeated measurements were not recorded. |
| Two-profile CI footprint report | PENDING | Standard release and compact profiles, JSON report, and Actions summary are implemented locally; remote CI and artifacts still need verification. |

Earlier failed runs exposed and fixed a malformed `rustup` command, missing lockfile at checkout, and omitted egui font licences. The successful runs above are the original P0.0 acceptance evidence; the new profile/report changes still need remote validation.

## P0 gates

| Gate | Status | Evidence or next step |
| --- | --- | --- |
| G1 Build | PASS for original P0.0; updated distribution pending | Locked native CI and three original downloadable unsigned artifacts linked above. The new standard/compact matrix and JSON reports are not yet verified. |
| G2 IMAP | NOT RUN | P0.2. |
| G3 POP3 | NOT RUN | P0.3. |
| G4 Gmail | NOT RUN | P0.4. |
| G5 GUI workload | NOT RUN | P0.5. |
| G6 Streaming | NOT RUN | P0.2 and P0.7. |
| G7 Privacy | NOT RUN | P0.6. |
| G8 Safety | NOT RUN | P0.1 and protocol transcript tests. |
| G9 Evidence | NOT RUN | Benchmark report in P0.7. |

## Next task and outstanding decisions

Complete the two-profile CI and artifact verification before P0.1. P0.1 then covers models, errors, read-only policy, session/path model, and mock fixtures, with no real connection. Rust/egui remains the chosen P0 architecture; distribution profile selection waits for controlled standard-versus-compact comparisons. Protocol adapters, OAuth, and persistent storage are unselected. Startup, PSS/private memory, 100,000-row and streaming benchmarks remain outstanding.

The current workspace has an empty read-only `.git` mount. Git metadata lives in `.git-local/.git`; `git -C .git-local status` works, while plain `git status` does not. Shell Git cannot consistently resolve `github.com`, so GitHub integration commits have different history from the local workaround. Re-clone into a normal directory for conventional Git use. No real mailbox or credentials were used.
