<!-- SPDX-License-Identifier: MPL-2.0 -->
# Status — 2026-12-07

## P0.4 Gmail identity and storage accounting — complete

The core now includes Gmail-specific storage accounting for synthetic IMAP rows. Logical folder entry totals remain separate from unique `X-GM-MSGID` totals; 64-bit IDs preserve decimal text, and missing IDs/sizes produce explicit partial accounting instead of invented values. Label accounting preserves label text, including Unicode and escaped label names.

The live IMAP metadata fetch requests `X-GM-MSGID`, `X-GM-LABELS`, and `X-GM-THRID` only for a `GmailImap` account when the extension is advertised or verified. `async-imap` exposes message ID and labels in the pinned version. Thread ID remains optional and is not claimed by P0.4 because the pinned fetch API does not expose `X-GM-THRID`.

No Gmail, label, folder or message mutation path was added. POP3 is unchanged and cannot expose Gmail IMAP extensions.

| P0.4 check | Result | Evidence |
| --- | --- | --- |
| 64-bit Gmail identity | PASS | Synthetic tests preserve `9007199254740993` and decimal output. |
| Deduplicated storage | PASS | Three 10 MiB folder entries report 30 MiB logical and 10 MiB unique. |
| Labels and partial metadata | PASS | Label Unicode/escaping and missing-ID/missing-size fixtures remain explicit. |
| Synthetic IMAP FETCH | PASS | `async-imap` transcript test verifies Gmail ID and labels in metadata. |
| Real Gmail account | NOT RUN | No account or credentials were used. |
| Gmail mutations | NOT RUN | No mutation implementation or mutation testing exists by scope. |

## P0.3 read-only POP3 engine — validation in progress

The core now has a fixed-command POP3 adapter using the existing Tokio and verified Rustls stack. It supports implicit TLS and required STLS, password/app-password login, CAPA, STAT, LIST, optional UIDL and TOP, NOOP, bounded streaming RETR and QUIT. Capabilities are re-probed after STLS and authentication; CAPA absence on implicit TLS is tolerated. Level 0 size listing does not download headers or bodies. Level 1 TOP is explicit; Level 2 RETR requires an explicit caller or permitted fallback. POP3 numbers are tied to a connection epoch, UIDL is used only when provided, and the CLI's INBOX is virtual. The core read-only policy applies at the adapter boundary, and no `DELE` command is exposed. The GUI remains disconnected.

The synthetic POP3 server uses generated test certificates and fake credentials. Tests exercise verified TLS/STLS, certificate and hostname rejection, authentication and redacted errors, optional CAPA/UIDL/TOP, empty mailboxes, number changes, malformed/truncated responses, cancellation, timeouts, long lines, dot-stuffing and a stalled destination. A 50 MiB-plus RETR is byte-checked into a real file on Linux/macOS; Windows uses a bounded byte-verifying sink while its large disk destination test remains under investigation. Command transcripts assert that `DELE` is absent. These are local fixture results, not proof of real POP3 interoperability or a measured peak-memory bound. `Cargo.lock` remains at 369 packages, unchanged from P0.2; no dependency or notice was added. See [ADR 0005](adr/0005-p03-pop3-adapter.md), [ARCHITECTURE.md](ARCHITECTURE.md) and [TESTING.md](TESTING.md).

| P0.3 check | Result | Evidence |
| --- | --- | --- |
| Local formatting and packaging | PASS | `cargo fmt --all -- --check`; six `python -m unittest discover -s scripts -p 'test_*.py'` tests. |
| Local Rust tests | NOT RUN | `cargo test --workspace --locked --offline` cannot resolve uncached `async-imap`; local crates.io DNS is unavailable. |
| Native validation and security | IN PROGRESS | Latest [feature-branch validation](https://github.com/spradeep/mailscalpel/actions/runs/46244399278) on commit `a9eecea` was running when the GitHub connector expired. Earlier iterations passed Linux/macOS and dependency review; Windows large-transfer tests exceeded the former 300-second deadline. Final native status is unverified. |
| Real POP3 account | NOT RUN | No real account was accessed. Manual interoperability remains open; synthetic TLS tests do not substitute for it. |
| Physical GUI launch | NOT RUN | P0.3 did not change the disconnected GUI; earlier maintainer Linux launch evidence remains below. |

P0.3 does not add Gmail-specific networking, persistent credentials, MIME decoding, GUI integration, attachment rewriting or remote mutations. No public release or release tag was created.

## P0.2 read-only IMAP engine — complete

The core has a fixed-command IMAP adapter using `async-imap` 0.12.0, verified Rustls TLS, implicit TLS or required STARTTLS, password/app-password LOGIN, CAPABILITY, LIST, EXAMINE, UID SEARCH/FETCH, bounded header and text preview, BODYSTRUCTURE, and 64 KiB partial `BODY.PEEK` transfers to a caller-owned sink. Commands are mediated by the P0.1 immutable read-only policy. The diagnostic CLI prompts for the secret and offers `connect`, `folders`, `messages` and `headers`; the GUI remains disconnected. OAuth login, POP3 networking, MIME decoding and GUI integration remain outside P0.2.

The synthetic TLS server tests cover valid and invalid certificates, authentication failure and redaction, STARTTLS refusal, folder attributes, UIDVALIDITY invalidation, UID metadata, `BODY.PEEK` transcript assertions, malformed responses, disconnect, timeout, cancellation, mutation rejection, 50 MiB plus 5 bytes to a bounded counting sink, and the same payload to a real temporary file. The file test checks exact length and every byte; no process peak-memory measurement or decoded attachment-streaming claim is made. The parser buffers each fetched literal, so the adapter limits every partial request to 64 KiB and rejects oversized literal announcements before the parser sees them. The 8 MiB `UID SEARCH ALL` cap may reject very large mailboxes. A maintainer-observed real generic IMAP connection to an empty mailbox is recorded below; non-empty mailbox reads and physical Windows/macOS launches remain unverified.

The maintainer explicitly approved proceeding to P0.3 without additional real-message checks. Real non-empty metadata fetching, message header retrieval, unread-flag preservation and broader IMAP provider interoperability are deferred to P0.7, and remain **NOT RUN**. Gmail authentication and interoperability are also untested; Gmail-specific implementation belongs to P0.4 and later manual interoperability checks remain for P0.7. None of these unperformed checks is counted as a P0.2 pass.

`Cargo.lock` grows from 305 packages at P0.1 to 369 at P0.2 (64 additional packages). Tokio is pinned to 1.53.3 to address RUSTSEC-2026-0386. The security scan retains narrowly reasoned exceptions for two informational, unmaintained transitive crates (`chrono` and `pin-utils`) with a 2027-02-28 review date; no patched versions are available. See [ADR 0004](adr/0004-p02-imap-adapter.md), [ARCHITECTURE.md](ARCHITECTURE.md) and [TESTING.md](TESTING.md).

| P0.2 check | Result | Evidence |
| --- | --- | --- |
| Local formatting and packaging | PASS | `cargo fmt --all -- --check`; six `python -m unittest discover -s scripts -p 'test_*.py'` tests. |
| Local Rust tests | NOT RUN | `cargo test --workspace --locked --offline` cannot resolve uncached `async-imap`; local crates.io DNS is unavailable. |
| Native validation, security and footprint | PASS | [Feature-branch validation](https://github.com/spradeep/mailscalpel/actions/runs/46232216216), commit `b408b6d`: Ubuntu 24.04 x64, Windows 2025 x64 and macOS 15 ARM64 passed fmt, Clippy, workspace and all-feature tests, release and compact builds, footprint/package checks and CLI smoke. Linux also passed `cargo deny` advisories/licences/sources and complete third-party notice verification. Exact bytes and Linux glibc floors are in [BENCHMARKS.md](BENCHMARKS.md). |
| Main-branch validation and automatic downloads | PASS | [Main validation](https://github.com/spradeep/mailscalpel/actions/runs/46232663794) and [compact development artifacts](https://github.com/spradeep/mailscalpel/actions/runs/46233280052), both for commit `f53b19b`. All four validation jobs passed; the artifact workflow uploaded Linux x64, Windows x64 and macOS ARM64 compact archives with checksums and footprint reports. |
| Maintainer real-server IMAP check | PARTIAL | The GitHub-generated compact Linux x86_64 executable ran successfully. Verified TLS and IMAP LOGIN succeeded against a generic IMAP test server, with an interactive password prompt. LIST returned INBOX; EXAMINE/message listing returned `UIDVALIDITY=1795937990` and `EXISTS=0`. UIDVALIDITY was consistent across successful repeated connections, and the empty mailbox caused no errors. One `AuthenticationRejected` error preceded successful authentication; whether the rejected password was incorrect is unconfirmed. No server hostname, account address or credential is recorded here. Non-empty mailbox metadata, headers, unread-flag preservation and Gmail interoperability remain untested. |

## P0.1 core architecture — complete

The shared core now contains account-scoped mailbox, message and attachment identities; protocol-specific capability states; structured, redacted errors; an immutable read-only policy; standard, portable and private path resolution; a disconnected → ready → closed session lifecycle; credential acquisition boundaries; and synthetic in-memory IMAP, POP3 and Gmail mocks. At the P0.1 checkpoint, no real connection, persistent credential storage, mail export or remote mutation was implemented; both frontends were disconnected.

| P0.1 check | Result | Evidence |
| --- | --- | --- |
| Identity and partial metadata | PASS | Core tests distinguish IMAP UID/UIDVALIDITY, POP3 session epochs and UIDL, account scope, attachment part paths and Gmail `u64` IDs above 2^53. Unknown size/read/date values remain `None`; labels are associations, and no P0.4 deduplication is claimed. |
| Capability and provider boundary | PASS | Tests distinguish IMAP and POP3 capability types; advertised support does not count as verified; Gmail provider identity does not itself establish extension support. |
| Core read-only policy | PASS | All modeled IMAP and POP3 mutations are rejected before a mock adapter receives a request; session and adapter account/protocol checks pass. Real protocol transcript tests remain for P0.2–P0.3. |
| Paths and cleanup | PASS | Tests cover Linux, Windows and macOS path choices, portable marker, macOS `.app` location, explicit data directory precedence, conflicts, private override and missing host directories. Private mode returns no data root; closing a mock session leaves an explicit user export untouched. No app-managed temporary files or file deletion exist. |
| Authentication and mocks | PASS | Password, app-password and future OAuth method labels exist without login flow. Secret/account/message `Debug` output is redacted. Synthetic IMAP, POP3 and Gmail fixtures are in memory and open no socket. |
| Local validation | PASS | Rust 1.100.1; `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked --offline -- -D warnings`, `cargo test --workspace --locked --offline`, `cargo test --workspace --all-features --locked --offline` (16 P0.1 integration tests plus the existing core unit test), `cargo build --workspace --release --locked --offline`, `cargo build --workspace --profile compact --locked --offline`, and six Python packaging tests passed. Both local profiles were packaged with `scripts/package.py` using the `.git-local` workaround. |
| Cross-platform CI and automatic artifacts | PASS | [Validation run](https://github.com/spradeep/mailscalpel/actions/runs/46222660092), commit `0544d9c`: Ubuntu 24.04 x64, Windows 2025 x64 and macOS 15 ARM64 passed formatting, Clippy, both workspace test modes, release and compact builds, footprint packaging and CLI smoke. Linux also passed `cargo deny` advisories/licences/sources and verified 55 licence sections. The successful run triggered [compact development artifacts](https://github.com/spradeep/mailscalpel/actions/runs/46222994333) for Linux x64, Windows x64 and macOS ARM64 from the same commit; all three uploaded. |

The P0.1 core added no dependency to `Cargo.toml` or `Cargo.lock`; those modules use the standard library. Path resolution is a policy calculation and does not create directories. `Secret` clears its owned bytes on drop as a best effort, but this does not prevent OS swap, dumps or pre-existing copies. See [ARCHITECTURE.md](ARCHITECTURE.md) and [ADR 0003](adr/0003-p01-core-boundaries.md).

## P0.0 finalization

MailScalpel is the final product name. The three crates are `mailscalpel-core`, `mailscalpel-gui`, and `mailscalpel-cli`; the binaries are `mailscalpel` and `mailscalpel-cli`. The shared core identity, clap CLI, disconnected egui GUI, MPL-2.0 licence, pinned Rust 1.100.1 toolchain, `Cargo.lock`, native CI, and two stripped release profiles remain in place. At the P0.0 checkpoint, no mail networking, persistence or remote mutation existed. No release tag or public release was created.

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
| G2 IMAP | PARTIAL | P0.2 native synthetic TLS/STARTTLS, authentication, LIST, EXAMINE, UID and PEEK tests pass. Maintainer observed verified TLS login, folder listing, stable UIDVALIDITY and empty-mailbox handling on a real generic IMAP server. Non-empty metadata/header reads and real unread-flag preservation remain unverified. |
| G3 POP3 | PARTIAL | P0.3 synthetic verified TLS/STLS, protocol, streaming and safety tests; real POP3 interoperability remains untested. |
| G4 Gmail | PARTIAL | P0.4 synthetic X-GM-MSGID/LABELS and accounting fixtures pass; real Gmail account interoperability remains NOT RUN. |
| G5 GUI workload | NOT RUN | P0.5. |
| G6 Streaming | PARTIAL | P0.2 synthetic 50 MiB raw EML and encoded MIME-part tests, plus P0.3 50 MiB-plus POP3 RETR to a file; decoded attachment streaming and peak memory measurement remain for later gates. |
| G7 Privacy | NOT RUN | P0.1 private no-write boundary passes locally; full privacy gate remains for P0.6. |
| G8 Safety | PARTIAL | P0.1 core lock, P0.2 IMAP transcript checks and P0.3 POP3 no-DELE transcript tests; broader real-provider checks remain. |
| G9 Evidence | NOT RUN | Controlled benchmarks and broader portability report in P0.7. |

## Next task and outstanding decisions

P0.4 core and synthetic fixture implementation is complete. P0.5 is next: minimal asynchronous GUI/CLI wiring, text preview and a virtualized 100,000-row table. P0.3 native validation and real Gmail interoperability remain outstanding; neither should be inferred from fixture-only results. Continue the Rust + egui architecture. Choose a default distribution profile only after controlled runtime measurements, including PSS and private memory when available. OAuth login and persistent storage remain unimplemented. `THIRD_PARTY_NOTICES.md` contains cargo-about generated licence texts for the selected platform targets; CI checks its contents against a fresh generation.

The current workspace has an empty read-only `.git` mount. Git metadata lives in `.git-local/.git`; `git -C .git-local status` works, while plain `git status` does not. Shell Git cannot consistently resolve `github.com`, so GitHub integration commits have different history from the local workaround. Re-clone into a normal directory for conventional Git use. CI used no real mailbox or credentials; the maintainer's manual server test is reported without publishing connection details or secrets. Actions are currently referenced by major tags (`@v4`), rather than immutable SHAs; reviewing and pinning action commits is a remaining workflow-hardening decision.
