<!-- SPDX-License-Identifier: MPL-2.0 -->
# Status — 2026-11-28

## Completed milestone: P0.0

The three-crate workspace, shared core startup identity, clap CLI, disconnected egui GUI, MPL-2.0 licence, documentation, pinned Rust 1.100.1 toolchain, `Cargo.lock`, native CI, and unsigned artifact workflow are in place. No mail networking, persistence, or remote mutation exists. The lockfile resolves 305 packages and matches the GitHub-generated blob hash `471da14`.

| Check | Result | Evidence |
| --- | --- | --- |
| Local formatting and manifest | PASS | `cargo fmt --all -- --check`; `cargo metadata --locked --offline --format-version 1 --no-deps`. |
| Local core unit test | PASS | `rustc --edition 2024 --test crates/mailbox-core/src/lib.rs` and test executable: 1 passed. |
| Local dependency checks | NOT RUN | Local Rust is 1.100.0 without rustup; crates.io DNS fails and eframe is not cached. `cargo test --workspace --locked --offline` stops before compilation at uncached clap 4.6.10. Clippy and release build stop at the same point. |
| Native CI | PASS | [Validation run](https://github.com/spradeep/mailscalpel/actions/runs/46172188600): Ubuntu 24.04 x64, Windows 2025 x64, macOS 15 arm64 all passed formatting, Clippy, workspace tests, all-feature tests, release build, and CLI help smoke check with `--locked`. |
| Dependency review | PASS | Same validation run: `cargo deny check advisories licenses sources` passed after explicit review of egui font licences OFL-1.1 and Ubuntu-font-1.0. A full redistribution notice inventory remains for public release. |
| Unsigned archives | PASS | [Artifact run](https://github.com/spradeep/mailscalpel/actions/runs/46172789456): Linux x64, Windows x64, macOS ARM64 jobs passed. Each package script checked expected archive members and ZIP CRC, wrote build metadata and a SHA-256 checksum, and uploaded an artifact. The artifacts expire after 14 days. |
| Physical GUI launches | NOT RUN | CI compiled the GUI on each OS; no physical desktop launch was performed. |
| Benchmarks | NOT RUN | P0.0 has no performance measurements. |

Earlier failed runs exposed and fixed a malformed `rustup` command, missing lockfile at checkout, and omitted egui font licences. The successful runs above are the acceptance evidence; no failed result is being counted as a pass.

## P0 gates

| Gate | Status | Evidence or next step |
| --- | --- | --- |
| G1 Build | PASS | Locked native CI and three downloadable unsigned artifacts linked above. Physical GUI launch remains a manual portability check. |
| G2 IMAP | NOT RUN | P0.2. |
| G3 POP3 | NOT RUN | P0.3. |
| G4 Gmail | NOT RUN | P0.4. |
| G5 GUI workload | NOT RUN | P0.5. |
| G6 Streaming | NOT RUN | P0.2 and P0.7. |
| G7 Privacy | NOT RUN | P0.6. |
| G8 Safety | NOT RUN | P0.1 and protocol transcript tests. |
| G9 Evidence | NOT RUN | Benchmark report in P0.7. |

## Next task and outstanding decisions

P0.1 is next: models, errors, read-only policy, session/path model, and mock fixtures, with no real connection. Rust/egui remains provisional until P0.7 measurements. Protocol adapters, OAuth, and persistent storage are unselected. There is no benchmark result yet.

The current workspace has an empty read-only `.git` mount. Git metadata lives in `.git-local/.git`; `git -C .git-local status` works, while plain `git status` does not. Shell Git cannot consistently resolve `github.com`, so GitHub integration commits have different history from the local workaround. Re-clone into a normal directory for conventional Git use. No real mailbox or credentials were used.
