<!-- SPDX-License-Identifier: MPL-2.0 -->
# Status — 2026-11-29

## P0.1 core architecture — complete

The shared core now contains account-scoped mailbox, message and attachment identities; protocol-specific capability states; structured, redacted errors; an immutable read-only policy; standard, portable and private path resolution; a disconnected → ready → closed session lifecycle; credential acquisition boundaries; and synthetic in-memory IMAP, POP3 and Gmail mocks. No real connection, persistent credential storage, mail export or remote mutation is implemented. The GUI and CLI remain disconnected.

| P0.1 check | Result | Evidence |
| --- | --- | --- |
| Identity and partial metadata | PASS | Core tests distinguish IMAP UID/UIDVALIDITY, POP3 session epochs and UIDL, account scope, attachment part paths and Gmail `u64` IDs above 2^53. Unknown size/read/date values remain `None`; labels are associations, and no P0.4 deduplication is claimed. |
| Capability and provider boundary | PASS | Tests distinguish IMAP and POP3 capability types; advertised support does not count as verified; Gmail provider identity does not itself establish extension support. |
| Core read-only policy | PASS | All modeled IMAP and POP3 mutations are rejected before a mock adapter receives a request; session and adapter account/protocol checks pass. Real protocol transcript tests remain for P0.2–P0.3. |
| Paths and cleanup | PASS | Tests cover Linux, Windows and macOS path choices, portable marker, macOS `.app` location, explicit data directory precedence, conflicts, private override and missing host directories. Private mode returns no data root; closing a mock session leaves an explicit user export untouched. No app-managed temporary files or file deletion exist. |
| Authentication and mocks | PASS | Password, app-password and future OAuth method labels exist without login flow. Secret/account/message `Debug` output is redacted. Synthetic IMAP, POP3 and Gmail fixtures are in memory and open no socket. |
| Local validation | PASS | Rust 1.100.1; `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked --offline -- -D warnings`, `cargo test --workspace --locked --offline`, `cargo test --workspace --all-features --locked --offline` (16 P0.1 integration tests plus the existing core unit test), `cargo build --workspace --release --locked --offline`, `cargo build --workspace --profile compact --locked --offline`, and six Python packaging tests passed. Both local profiles were packaged with `scripts/package.py` using the `.git-local` workaround. |
| Cross-platform CI and automatic artifacts | PASS | [Validation run](https://github.com/spradeep/mailscalpel/actions/runs/46222660092), commit `0544d9c`: Ubuntu 24.04 x64, Windows 2025 x64 and macOS 15 ARM64 passed formatting, Clippy, both workspace test modes, release and compact builds, footprint packaging and CLI smoke. Linux also passed `cargo deny` advisories/licences/sources and verified 55 licence sections. The successful run triggered [compact development artifacts](https://github.com/spradeep/mailscalpel/actions/runs/46222994333) for Linux x64, Windows x64 and macOS ARM64 from the same commit; all three uploaded. |

The new core adds no dependency to `Cargo.toml` or `Cargo.lock`; all P0.1 modules use the standard library. Path resolution is a policy calculation and does not create directories. `Secret` clears its owned bytes on drop as a best effort, but this does not prevent OS swap, dumps or pre-existing copies. See [ARCHITECTURE.md](ARCHITECTURE.md) and [ADR 0003](adr/0003-p01-core-boundaries.md).

## P0.0 finalization

MailScalpel is the final product name. The three crates are `mailscalpel-core`, `mailscalpel-gui`, and `mailscalpel-cli`; the binaries are `mailscalpel` and `mailscalpel-cli`. The shared core identity, clap CLI, disconnected egui GUI, MPL-2.0 licence, pinned Rust 1.100.1 toolchain, `Cargo.lock`, native CI, and two stripped release profiles remain in place. No mail networking, persistence, or remote mutation exists. No release tag or public release was created.

The maintainer launched the original and earlier compact GUIs on an Arch-based Linux desktop, including standalone execution outside the source repository. The maintainer subsequently confirmed successful physical launches of the final named `mailscalpel` GUI and `mailscalpel-cli` executables on that Linux desktop. The original unstripped GUI was approximately 11 MB; stripping reduced it to approximately 8.0 MB. Original RSS was 83,744 KiB versus 81,528 KiB for compact; CPU observations were 0.7% versus 0.4%. Direct libraries observed were `libgcc_s`, `libm`, and `libc`, with the system loader and vDSO present. Runtime graphics libraries included Mesa, Gallium, LLVM, EGL, Wayland, X11, DRM, and xkbcommon. No embedded browser runtime was observed. The `xkbcommon` `en_IN` warning may reflect the host environment; no locale override was added. RSS includes shared mappings and is not solely application-owned memory. PSS and private memory were not measured. Hardware, measurement method, exact original build flags, sample duration and exact MB unit were not recorded. See [BENCHMARKS.md](BENCHMARKS.md).

| Check | Result | Evidence |
| --- | --- | --- |
| Local formatting, metadata, packaging and notice tests | PASS | `cargo fmt --all -- --check`; `cargo metadata --locked --offline --format-version 1 --no-deps`; `python -m unittest discover -s scripts -p 'test_*.py'` (6 passed). |
| Local dependency builds at P0.0 | NOT RUN | At the P0.0 checkpoint, local Rust was 1.100.0 without rustup, crates.io DNS failed and eframe was not cached. Rust 1.100.1 and the cached dependencies are available for P0.1 validation above. |
| Native validation and security after rename | PASS | [Validation run](https://github.com/spradeep/mailscalpel/actions/runs/46187222535), commit `354c199`: Ubuntu 24.04 x64, Windows 2025 x64 and macOS 15 ARM64 passed formatting, Clippy, workspace and all-feature tests, standard and compact builds, footprint/package checks and CLI smoke. The separate Linux job passed `cargo deny` advisories/licences/sources and verified all 55 complete cargo-about licence sections. |
| Profile artifacts and reports after rename | PASS | [Artifact run](https://github.com/spradeep/mailscalpel/actions/runs/46179702013) on commit `64d6b96`: six jobs passed for two profiles × three OSes. All six downloadable artifact names begin `mailscalpel-` and include OS, architecture and profile. Product ZIPs contain the final binary names, complete notices, SHA-256 checksum and JSON footprint report; package script checked ZIP members, CRC and executable permissions on Linux/macOS. Artifacts expire after 14 days. |
| Automatic compact development artifacts | PASS | [Development artifact run](https://github.com/spradeep/mailscalpel/actions/runs/46187541823), commit `354c199`: Linux x64, Windows x64 and macOS ARM64 compact packages uploaded after successful main-branch validation. The workflow checks out the exact validated SHA. |
| Versioned release workflow | DRY RUN PASS | [Branch-only dry run](https://github.com/spradeep/mailscalpel/actions/runs/46187618442), commit `5086608`, passed native validation, dependency/licence review, all six `v0.0.1-alpha.1` package jobs and the aggregate checksum/content verifier. The draft-release job was skipped, as intended for a branch run. The temporary branch trigger was removed afterward. Final workflow retains manual dispatch and `v*` tag triggers; the tag path and actual GitHub Release creation remain NOT RUN pending owner approval. |
| CI footprint | PASS | Exact GUI, CLI and product ZIP bytes are in [BENCHMARKS.md](BENCHMARKS.md), JSON reports and job summaries. Target architecture, toolchain, profile and commit are recorded; Linux reports direct `DT_NEEDED` libraries and maximum required `GLIBC_` symbol version. macOS reports `otool -L` dependencies. Windows `dumpbin` was unavailable on PATH, recorded as unknown. |
| Physical desktop launches | PARTIAL | The maintainer confirmed physical launch of the final named GUI and CLI on Arch-based Linux. Windows and macOS physical GUI launches remain unverified. |
| Controlled runtime benchmark | NOT RUN | CI did not measure CPU, startup time, RSS, PSS or private memory. No standard-versus-compact runtime comparison or default distribution profile selection has been made. |

Standard release is performance-oriented with opt-level 3, stripped symbols and thin LTO. Compact is size-oriented with opt-level `z`, stripped symbols, fat LTO and one codegen unit. Both were benchmarked for binary and archive size; no UPX was used. The earlier maintainer observations predate these exact profiles, so they are not a controlled comparison of the new builds.

## P0 gates

| Gate | Status | Evidence or next step |
| --- | --- | --- |
| G1 Build | PASS | Locked native CI, six downloadable final-name profile artifacts, automatic compact artifacts and maintainer-confirmed final-name GUI and CLI physical launches on Linux. Windows/macOS physical GUI launches remain manual checks. |
| G2 IMAP | NOT RUN | P0.2. |
| G3 POP3 | NOT RUN | P0.3. |
| G4 Gmail | NOT RUN | P0.4. |
| G5 GUI workload | NOT RUN | P0.5. |
| G6 Streaming | NOT RUN | P0.2 and P0.7. |
| G7 Privacy | NOT RUN | P0.1 private no-write boundary passes locally; full privacy gate remains for P0.6. |
| G8 Safety | NOT RUN | P0.1 core default lock passes locally; real protocol transcript checks remain for P0.2–P0.3. |
| G9 Evidence | NOT RUN | Controlled benchmarks and broader portability report in P0.7. |

## Next task and outstanding decisions

P0.1 acceptance checks passed locally and on native CI. P0.2 is next but has not started: implement and test a genuinely read-only IMAP adapter, TLS and bounded streaming spike. Continue the Rust + egui architecture. Choose a default distribution profile only after controlled runtime measurements, including PSS and private memory when available. Real protocol adapters, OAuth and persistent storage remain unselected. `THIRD_PARTY_NOTICES.md` contains cargo-about generated licence texts for the selected platform targets; CI checks its contents against a fresh generation.

The current workspace has an empty read-only `.git` mount. Git metadata lives in `.git-local/.git`; `git -C .git-local status` works, while plain `git status` does not. Shell Git cannot consistently resolve `github.com`, so GitHub integration commits have different history from the local workaround. Re-clone into a normal directory for conventional Git use. No real mailbox or credentials were used. Actions are currently referenced by major tags (`@v4`), rather than immutable SHAs; reviewing and pinning action commits is a remaining workflow-hardening decision.
