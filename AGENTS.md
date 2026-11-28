# Mailbox Toolkit — Codex project specification and P0 implementation plan

**Status:** Initial engineering specification | **Working name:** `mailbox-toolkit` (not a final product name) | **Licence:** MPL-2.0 | **Scope of first implementation:** P0 only

This document is intended to be placed at the repository root as `AGENTS.md` so Codex can use it as persistent repository guidance. It is both a product specification and a bounded implementation plan. The product owner is an experienced programmer but relatively new to Rust. Optimize for readability, incremental delivery, reproducibility and maintainability rather than clever Rust abstractions.

## 1. Product vision

Build a lightweight, open-source POP3/IMAP mailbox inspection, analysis, maintenance and archival utility inspired by Ultrafunk Popcorn and IMAPSize. It is a mailbox toolbox, not a conventional email client. It must run on Windows, Linux and macOS, including from removable flash drives, without a mandatory installer or background service. A GUI is the primary interactive interface; a CLI shares its core. No hosted backend, mandatory account registration, telemetry, embedded browser, SMTP, compose window, calendar or contacts. Network access must be initiated by the user, except explicitly configured future jobs and the network traffic necessary to complete requested operations.

### Agreed product decisions

- Portable mode and private sessions are first-class features; private mode avoids persistent plaintext and uses encrypted temporary storage if unavoidable. No file shredding implementation or forensic-erasure promises.
- Text-only message preview; convert HTML-only messages to plain text. Explicit exports for external viewing; do not auto-open HTML or attachments.
- Storage analyser and advanced filters, with POP3-aware progressive fetching.
- Gmail-aware identity, folder/label accounting and mutation semantics from the outset.
- Password/app-password authentication initially; OAuth architecture and development-only implementation, hidden from public release until ready. No public OAuth client credentials committed.
- Per-message actions eventually include download individual attachments, download all attachments, and download selected/all attachments and strip them from the remote message safely (IMAP only).
- Read-only lock, default on, enforced by the core.
- MPL-2.0 licensing; name deferred.
- Rust + egui is the preferred candidate, not yet proven. P0 tests the choice before committing to full implementation.

## 2. Instructions for Codex and contributors

1. Start by inspecting the repository, existing instructions, git status and toolchain. Do not overwrite existing work or reset user changes. If empty, initialize the proposed skeleton; otherwise adapt it conservatively.
2. Implement only the requested P0 milestone. Do not silently begin P1, add a production database, build a complete GUI, implement destructive remote actions or add unrelated features. Keep later features in documentation.
3. Work in small independently testable changes. Before each milestone state the intended files, rationale and acceptance tests. After it, report actual commands/results, failures, skipped tests, assumptions and remaining tasks. Do not claim tests passed if not run.
4. Explain non-obvious Rust concepts in plain language, especially ownership/borrowing, `Result`, lifetimes, async cancellation, channels and feature flags. Prefer straightforward concrete structs/enums and functions; introduce traits only at meaningful boundaries. Avoid unnecessary generics, macros, lifetime gymnastics, `unsafe`, and premature optimization. Avoid `unwrap`/`expect` in runtime paths; reasonable test-only use is fine. Use idiomatic Rust, not a literal translation of another language.
5. Choose the current supported stable Rust version after checking upstream/tool availability; pin the exact version in `rust-toolchain.toml`, record MSRV if declared, and commit `Cargo.lock`. Verify actual crate APIs and licences using official documentation and resolved metadata rather than inventing versions or methods. Prefer maintained dependencies; document each major choice and rejected alternatives.
6. Never put actual email contents, passwords, tokens, private addresses, user mailbox dumps or secrets into source, fixtures, logs, CI artifacts, command-line examples or prompts. Use synthetic fixtures and local test servers. Never connect to a real account without explicit owner action. Never mutate a real mailbox during P0.
7. Do not push, publish a release, alter branch protection, create external resources, or install global dependencies without authorization. Local code and workflow files may be prepared. Prefer feature branches and reviewable commits; do not commit automatically unless requested.
8. Do not rely on local machine paths, Bash-only developer commands, IDE-specific settings, or one OS. CI is the common validation environment. Document PowerShell and POSIX differences where needed.
9. Keep `docs/STATUS.md` current after each task: completed milestones, next task, blockers, commands, toolchain, benchmark results and outstanding decisions. Record significant architecture decisions under `docs/adr/`.

## 3. Scope: P0 proof of concept

P0 answers these questions with executable evidence: Can we build and run a small Rust desktop utility on all three platforms? Can we reliably fetch metadata and preview mail without changing server state? Can we recognize Gmail identities and avoid double counting? Can we remain responsive with 100,000 rows? Can we stream a large payload with bounded memory? Can a contributor work from a different device using CI alone?

P0 is deliberately read-only. It is not a public production release. The prototype may have a minimal GUI and limited CLI, but both must exercise the same core. No delete, move, append, expunge, attachment stripping, full backups, persistent credential vault, production OAuth flow, or full filter DSL in P0. OAuth interfaces must be designed now; a feature-gated developer-only token authentication proof may be implemented after base protocols work. Full provider consent/refresh integration is a later gated task.

### P0 acceptance gates

| Gate | Evidence |
| --- | --- |
| G1 Build | Locked workspace builds/tests on Windows, Linux, macOS CI; downloadable per-OS artifacts |
| G2 IMAP | TLS, authentication, list folders, EXAMINE, batched metadata, text preview via PEEK, unchanged read flags |
| G3 POP3 | TLS, authentication, LIST, UIDL/TOP capability/fallback handling, bounded RETR, no DELE |
| G4 Gmail | Synthetic extension responses, correct unsigned 64-bit IDs, deduplicated accounting and label associations; no mutation |
| G5 GUI | Virtualized sortable table with 100,000 synthetic rows, responsive background jobs, cancellation, text-only preview |
| G6 Streaming | 50 MiB or larger synthetic payload transferred to an explicit destination without buffering the entire payload in the application; measured memory |
| G7 Privacy | Private session writes no app-managed plaintext support files; test temporary encryption/key lifecycle if used; no credential logging |
| G8 Safety | Core rejects remote mutations; protocol transcript tests verify no write commands; default read-only |
| G9 Evidence | Benchmark report with hardware/OS/build details, actual size/startup/RAM results and limitations; CI run links or clear pending status |

Do not declare P0 complete if a gate is unverified. Report each as PASS, FAIL, or NOT RUN with evidence. Real Gmail interoperability and GUI launches on physical OSes may require manual owner testing; fixture-based results are not a substitute.

## 4. Proposed architecture

Use a Cargo workspace, initially three crates, not a crate per feature. Core is UI-independent; protocol adapters translate operations to server-specific commands. GUI and CLI never construct raw commands. Keep network and filesystem operations out of the GUI rendering loop. Shared core owns read-only policy, capabilities, identities, limits and error handling.

```text
GUI (egui/eframe)       CLI (clap)
         \              /
          application core
          jobs / safety / capabilities / models
         /          |             \
       IMAP        POP3       MIME / storage
        |           |              |
       TLS / auth / provider logic / local privacy
```

```text
mailbox-toolkit/
  AGENTS.md
  README.md
  LICENSE
  CONTRIBUTING.md
  SECURITY.md
  Cargo.toml
  Cargo.lock
  rust-toolchain.toml
  .gitignore
  .gitattributes
  deny.toml
  crates/
    mailbox-core/
      Cargo.toml
      src/
        lib.rs
        error.rs
        model.rs
        capability.rs
        policy.rs
        auth.rs
        jobs.rs
        protocol/{mod.rs,imap.rs,pop3.rs}
        provider/{mod.rs,gmail.rs}
        mime.rs
        storage.rs
        privacy.rs
      tests/
    mailbox-cli/{Cargo.toml,src/main.rs}
    mailbox-gui/{Cargo.toml,src/main.rs}
  tests/fixtures/       # synthetic EML and protocol transcripts
  scripts/              # only if cross-platform helper is justified
  packaging/           # later packaging; P0 simple archives
  docs/
    STATUS.md
    ARCHITECTURE.md
    P0-BENCHMARKS.md
    TESTING.md
    adr/
  .github/workflows/{ci.yml,artifacts.yml}
```

This is a target layout, not a requirement to create empty files. Add modules only when useful. Workspace `resolver` and edition must match pinned compiler. Keep public API documentation short and accurate. Use workspace shared dependencies where appropriate; avoid re-exporting library-specific protocol types into GUI or CLI.

### Dependency candidates (not version pins)

| Purpose | Candidate | Validation required |
| --- | --- | --- |
| Desktop | egui, eframe, egui_extras | virtual rows; Glow vs alternative; native dependencies, binary size |
| Runtime | tokio, tokio-util | cancellation, bounded channels, timeouts |
| IMAP | async-imap; evaluate io-imap or other maintained alternatives | streaming literal fetch, Gmail extensions, TLS, IDLE later, parser limits, capability access |
| POP3 | maintained crate or small dedicated adapter | streaming dot-unstuffing, multiline framing, TLS, CAPA, TOP, UIDL |
| TLS | rustls + compatible async adapter + system roots strategy | hostname/chain verification, platform roots, no insecure fallback |
| MIME | mail-parser, html2text | malformed messages, charset decoding, size/depth limits; full-buffer APIs not used for unbounded streaming |
| CLI | clap | portable argument handling and JSON output |
| Config | serde, toml | no credentials in config |
| Errors | thiserror; anyhow at binary boundaries if needed | typed actionable core errors |
| Secrets | secrecy, zeroize | redacted Debug, best-effort memory clearing |
| Temporary encryption | maintained AEAD crate, OS CSPRNG | authenticated chunked format, unique nonces, no plaintext fallback |
| OAuth | oauth2 or equivalent, optional | feature gating, token auth, no embedded secrets |
| Observability | tracing | no raw mail or auth data; private logging off |

Do not assume a library offers streaming or Gmail extensions merely because it parses IMAP. Build a focused test before selecting it. If a dependency buffers literals, test partial BODY.PEEK fetches or a different adapter. Record choice in ADR-001. Avoid writing a general IMAP parser from scratch. If no safe bounded approach is available, mark G6 blocked rather than misrepresenting streaming.

## 5. Domain model and safety contract

Proposed types (illustrative, not mandatory literal signatures):

```rust
pub enum Protocol { Imap, Pop3 }
pub enum AccessMode { ReadOnly, ReadWrite }
pub enum SessionMode { Standard, Portable, Private }
pub enum AuthMethod { Password, AppPassword, OAuth2 }
// Secret material is separate from serializable account configuration.
// Remote identifiers are account-scoped and never interchangeable.
```

Account config: opaque local account ID, display name, protocol, host, port, TLS mode, username, auth method, nonsecret preferences. Account IDs must not expose email addresses in filenames. Connection state: disconnected/connecting/authenticating/ready/scanning/cancelling/error. Capability model: advertised, verified or unknown support for optional operations. Do not assume capabilities based on provider name alone.

IMAP locator = account + mailbox identity/path + UIDVALIDITY + UID (nonzero u32). POP3 locator = account + session-local message number + optional UIDL; numbers are not durable across sessions. Gmail identity = account + X-GM-MSGID (u64, decimal string in JSON if needed to avoid JavaScript precision loss). Thread ID is not message identity. RFC Message-ID is neither unique nor guaranteed. Message summary = locator, size (u64), optional sender/recipient/subject/date/flags/attachment hint, metadata completeness. Folder membership separate from logical message. Unknown is not false or zero. Dates distinguish header Date from server INTERNALDATE; POP3 does not supply INTERNALDATE. Use checked arithmetic for byte totals.

Core policy defaults read-only and is immutable per P0 session. Do not expose a callable write method in P0 unless it is a tested rejection stub. GUI lock is a representation of actual core policy, not its implementation. CLI and GUI must not be able to bypass it. IMAP use EXAMINE and BODY.PEEK; no STORE, APPEND, MOVE, COPY, EXPUNGE, CLOSE or mailbox-management commands. POP3 no DELE; QUIT is safe only with no pending deletions. Future write mode requires explicit unlock and reviewed operation plan; private mode and read-only mode are independent concepts.

## 6. Protocol design and P0 tests

### IMAP

Connect with verified TLS (993 default), optionally explicit STARTTLS on 143 when supported; never send credentials before TLS or downgrade to cleartext. P0 may defer STARTTLS if clearly documented. Apply connection/read/write/operation timeouts. Discover CAPABILITY before/after auth as appropriate. List mailboxes, recognize delimiter and SPECIAL-USE attributes; account for IMAP mailbox encoding and quoted/literal names. Select via EXAMINE. Fetch UIDs, RFC822.SIZE, FLAGS, INTERNALDATE and limited envelope/header fields in bounded batches, progressively. Use UID commands, never sequence numbers as durable IDs. Handle unsolicited responses and UIDVALIDITY changes; invalidate stale results. Preview only on demand, via BODY.PEEK for chosen text part or bounded message fetch; preserve original read status. Use BODYSTRUCTURE only when necessary; its part sizes may be transfer-encoded, not decoded attachment byte counts.

Test synthetic empty folders, unusual mailbox names, large UID, sparse UID, missing headers, disconnect mid-literal, malformed/oversized response, cancellation, certificate rejection, no `\\Seen` mutation and commands allowed under lock. Use a local Dovecot integration service where practical; create fixtures and configure TLS with a test CA. Trust that CA explicitly in tests only. No public remote endpoints required for CI.

### POP3

Verified implicit TLS port 995; optional STLS port 110 only if secure and supported. Parse CRLF, +OK/-ERR, multiline termination and dot-stuffing correctly. LIST sizes first; UIDL and TOP may be unsupported even if expected. CAPA may be absent; handle errors safely and distinguish unavailable from authentication/transport failure. TOP n 0 for headers when supported; if unavailable, require explicit policy/user approval before bounded RETR of larger messages. Never use POP3 message number after reconnect without refreshing. RETR streams through a bounded buffer to user-selected output or a protected sink. Do not mark messages deleted. Test dot-stuffed lines, terminators split across reads, large lines/limits, absent CAPA/UIDL/TOP, size mismatch, network error and cancellation. Avoid concurrent commands unless adapter explicitly handles POP3 sequencing. Protocol fixtures and mock server should test invalid inputs.

### Gmail

Detect X-GM-EXT-1 advertised capability. Use X-GM-MSGID, X-GM-LABELS and optionally X-GM-THRID; fixture test IDs above 2^53, label escaping, Unicode, same message in multiple folders, same Message-ID on different messages, missing extension metadata. Use SPECIAL-USE rather than hardcoded English folder names. Distinguish folder logical total (sum of entries) from unique message size (sum per distinct Gmail identity). If some IDs missing, label unique counts partial/unknown instead of treating missing IDs as identical. Do not equate IMAP sizes with quota or actual bytes reclaimed. Test example: same 10 MiB message in Inbox, Important and All Mail = 30 MiB logical entries, 10 MiB unique size. Gmail POP3 does not expose these IMAP extensions; do not imply same support. No Gmail mutations in P0.

### Authentication

Secrets passed interactively or via approved secret provider; no command line password flags, no plaintext config, no logs. Generic username/password and app passwords share protocol mechanism; provider-specific UX differs. OAuth optional feature off in default/public build, no UI menu. Define credential/token interface; developer-only tests can exercise XOAUTH2/SASL formatting using fake tokens or mock server; actual token authorization/refresh and provider verification deferred unless explicitly requested. Google desktop OAuth eventual authorization code + PKCE/loopback; Microsoft may need OAuth and tenant policy; app-password availability varies. Do not promise Microsoft 365 compatibility with password auth.

## 7. Privacy, portability and file handling

Path resolution is a pure testable module: explicit `--data-dir` overrides normal persistent mode path; `--portable` or `portable.flag` beside executable (beside `.app` on macOS) selects portable data root; otherwise OS application directories. `--private` overrides persistent writes regardless of portable path. Reject conflicting flags or document precedence. On a read-only USB, show an actionable error or allow in-memory private operation; never silently fall back to host persistence. Do not modify signed macOS bundles. Use OS path APIs, not hardcoded separators. Treat removable drive disconnect and disk-full errors safely.

P0 uses in-memory configuration and metadata; path resolution tests do not imply full persistent modes implemented. Never cache mail bodies automatically. Private session must not write credentials, headers, mail body, account identity, history or logs in plaintext to app support files. Prefer RAM, stream explicit exports straight to user-selected destination. If temporary files are necessary, use an audited authenticated encryption library and per-session random key held only in memory. Use an authenticated chunked format with unique nonce per chunk, authenticated ordering/length and truncation detection; do not design novel cryptography. Restrict file access, use random filenames and dedicated app-owned directory. Zeroize key on close as best effort; cleanup encrypted remnants on next start after verifying ownership and no active session. No plaintext fallback when encryption fails. No shredding. If P0 can avoid temp files entirely, defer encrypted temp implementation and test no-write behavior now.

Private mode cannot guarantee no traces from OS swap, crash dumps, filesystem metadata, antivirus, external viewers or server logs. Explain this in README/UI. Explicit exports are user-owned and not cleaned automatically. Never recursively remove arbitrary user paths; reject symlink traversal, use app-owned directories, do not delete backups. No persisted secrets in P0; future portable vault uses Argon2id and AEAD; standard mode may use OS keyring. Never store private session key with temp data.

## 8. P0 GUI / CLI

GUI: classic split pane, account/folder list left, virtual message grid top/right, text preview below; visible read-only lock and session mode, progress, cancel, errors. No browser widget. Minimal connect dialog for host, port, protocol, username and masked password. Start disconnected; no startup network. Allow synthetic demo mode with 100,000 generated rows (no real personal data). Table columns: size, from, subject, date, read flag if available. Sort/filter simple size/from locally. Virtualize rows; do not clone/sort entire dataset on every frame. Run network jobs on runtime worker(s), use bounded event batches and coalesced UI updates, request repaint safely, stale job IDs ignored; no blocking in UI thread. Cancellation should close/recover protocol connection if a partial response leaves state ambiguous; UI must not claim success after cancellation.

CLI minimal examples (names illustrative):

```sh
mailbox-cli --help
mailbox-cli demo --count 100000
mailbox-cli inspect --protocol imap --host localhost --port 993 --username demo
mailbox-cli inspect --protocol pop3 --host localhost --port 995 --username demo
mailbox-cli benchmark --fixture synthetic
```

Prompt securely for password; noninteractive CI uses synthetic mock credentials only. No raw credential echo. `--json` output optional for P0 summaries; use decimal strings for Gmail u64 IDs. Document exit codes. CLI and GUI must call same core, not duplicate parsing/policy. Text preview: prefer text/plain, else HTML-to-text; decode declared charset with safe fallback, preserve Unicode, omit scripts/images and never fetch links/remote assets. Bound preview bytes, nesting, parts and decoding work. Strip unsafe control sequences from terminal/UI text (retain intended line breaks); raw source export explicitly separate. Render truncation notice.

## 9. P0 performance and robustness

Measure, don't promise. Initial aspirations: CLI <6 MiB, GUI <15 MiB (stretch <5 MiB), idle RSS <40 MiB, cold startup <1 s, smooth virtualized 100k rows. These are targets, not hard acceptance limits pending measurements. Record actual bytes, MiB, stripped/unstripped, compressed/uncompressed, OS, architecture, compiler, release profile, graphics backend, hardware and method. Compare opt-level 2 vs `s`/`z`, LTO as justified; never optimize blindly. Avoid UPX. Linux GUI may depend on X11/Wayland, OpenGL and compatible libc; no claim of fully static GUI. Use platform-native builds.

Benchmark synthetic 100k summaries, sort by size, scroll responsiveness, cancellation latency, 50–100 MiB streamed payload, peak RSS vs baseline, time to first rows and cold startup. Use deterministic seed, no giant committed fixtures; generate payload on demand. Check bytes/hash at sink and detect partial/corrupt output. Distinguish streaming raw EML vs decoded attachment: P0 proves bounded raw transfer and, if feasible, incremental decoding of a selected synthetic attachment; explicitly report if only raw streaming passes and leave attachment-streaming gate partially open. TLS/library buffering must be measured, not assumed. Bound channels, concurrent requests, per-response/line/header sizes, preview output and MIME nesting. Large export limits configurable, not arbitrary silent truncation. No panic on malformed input. If mock fixture provides only a memory sink, it does not prove real network-to-disk streaming.

## 10. Git and CI: cross-device workflow

GitHub repository is source of truth. A developer should be able to use Linux, Windows or macOS, including a browser-based Codex environment, without needing all three systems locally. Keep source, lockfile, toolchain, CI workflows, instructions and test fixtures in Git. Ignore target/, local config/data, logs, real EML files, archives, secrets, editor caches; explicitly allow synthetic fixture EML paths. Use .gitattributes for consistent source LF; protocol fixture CRLF generated explicitly or marked binary as appropriate. Do not commit build products.

### Required CI workflow (`.github/workflows/ci.yml`)

Trigger push and pull_request; manual workflow_dispatch. Default least privilege `contents: read`, no secrets in PR jobs, no `pull_request_target` for untrusted code. Use concurrency groups to cancel superseded branch runs. Set reasonable timeouts. Pin actions to reviewed commit SHAs where practical and annotate versions; if using tags initially document the tradeoff. Use pinned Rust toolchain; install rustfmt/clippy. Native matrix: Ubuntu, Windows, macOS using supported runner labels verified when implementing; record actual architecture rather than assuming runner label. `fail-fast: false` so failures on one OS do not hide others. Install only documented OS-specific dependencies required for GUI (e.g. graphics/window system development packages on Linux if needed). Cache Cargo registry/git/build with keys tied to OS, architecture, toolchain and lockfile; do not cache private data. Build from clean checkout using `--locked`.

Required checks (adapt features and commands to actual workspace):

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo test --workspace --all-features --locked
cargo build --workspace --release --locked
```

Use explicit feature matrix if all-features combines mutually exclusive backends. Ensure OAuth disabled by default and test developer feature separately. Add cargo-deny licence/advisory checks in dedicated Linux job; decide policy for each resolved dependency, not blanket ignore. A scheduled security scan is optional later. Integration tests with local mock server on all OSes; Dovecot container integration on Linux only initially. GUI compile on all, headless synthetic core benchmarks/tests; Linux GUI smoke may use virtual display, but real desktop launch is manual where CI cannot support it. No real mail credentials in CI. Tests should not require public network except dependency retrieval.

### Artifact workflow (`.github/workflows/artifacts.yml`)

Run on workflow_dispatch and optionally tags `v*`; reuse validation or require all checks before packaging. For P0 use unsigned CI artifacts, not public releases. Produce named archives per OS/architecture containing CLI, GUI executable, licence, README/quickstart, third-party notices when available and build metadata (commit, toolchain, target). Portable marker may be bundled in portable ZIP. Generate SHA-256 checksums; use cross-platform Python stdlib or platform-specific commands. Upload via GitHub Actions artifacts with retention (e.g. 14 days) and explicit missing-file failure. Never include local configs, secrets or test mails in artifacts. Linux x86_64, Windows x86_64, macOS native supported architecture first; additional ARM64, Intel macOS, universal2, AppImage and signing/notarization later, based on actual runner availability. Do not advertise unsupported targets. macOS .app bundling can be deferred in P0 if raw executable is clearly documented. Signing/notarization and SmartScreen/Gatekeeper UX are later blockers for broad distribution. Avoid release publishing permissions until owner explicitly enables release automation.

### Developer workflow

```sh
git clone <repository-url>
cd mailbox-toolkit
rustup show
cargo build --locked
cargo test --workspace --locked
cargo fmt --all -- --check
cargo run -p mailbox-gui -- --demo
```

Use actual commands after scaffold exists. Explain `cargo`, workspace, crates, features, lockfile and rustup in CONTRIBUTING.md; installation links official, not curl-to-shell instructions by default. Use branch per milestone, push from any device, review CI status and artifact downloads, fix failures before merging. Suggested branch protection: PR, required checks, no force pushes; owner configures it, Codex does not silently change it. If local toolchain unavailable, document CI as validation route; do not fabricate results. GitHub Actions matrix validates compilation, not physical portability.

## 11. Milestones (execute sequentially)

| ID | Deliverable | Done when |
| --- | --- | --- |
| P0.0 | Repo bootstrap, licence, docs, workspace, pinned toolchain, minimal GUI/CLI, CI/artifact workflows | fmt/clippy/test/build locally if possible; CI prepared and actual remote status documented; hello GUI/CLI artifacts |
| P0.1 | Shared models, errors, access policy, session/path model, mock fixtures | tests prove default lock, path precedence, IDs, redacted secrets; no real connection |
| P0.2 | IMAP read-only adapter + TLS + streaming spike | mock/local integration tests; EXAMINE/PEEK transcript; byte/hash and flags verified; ADR on library |
| P0.3 | POP3 read-only adapter | LIST/TOP/UIDL/RETR fixture tests, optional fallback, dot-stuffing, no DELE |
| P0.4 | Gmail capability + unique storage accounting | synthetic extension fixtures including large IDs and incomplete data; no mutation |
| P0.5 | Minimal async GUI/CLI wiring, text preview, virtual grid | synthetic 100k rows, cancellation, shared API, no remote content fetch |
| P0.6 | Private no-write checks, protected temporary storage if needed, optional OAuth token spike | privacy tests and docs; default feature exclusion, fake token tests if implemented |
| P0.7 | Benchmark and portability report, final cross-platform CI and artifact smoke checks | gate matrix, actual measurements, remaining risks, owner go/no-go on Rust/egui |

P0.0 should be the first Codex task; do not implement all milestones in one turn or PR. Run tests after each logical change. Keep P0.2 streaming tests reusable by P0.3. If P0.0 CI cannot run remotely until repository is pushed, finish workflow files and local checks, explicitly mark remote pending.

## 12. Later product requirements (DO NOT implement in P0)

### P1 — usable modern Popcorn

Multiple account profiles, secure standard/portable credential storage, session modes, safe local cleanup, read-only lock with explicit write unlock, folder browser, header/MIME/raw inspector, text-only preview, EML/text/original HTML export, optionally sanitized HTML export (separate security review), individual and all attachment exports, safe UID-based deletion with confirmations. Do not auto-open exported files. Attachment names untrusted: basename sanitization, Windows reserved names, traversal/symlink prevention, collision-safe names, no silent overwrite, size/cancellation limits, atomic writes where feasible. Per-email “Download all attachments” shows count, destination, expected size, progress and failures; define inline/nested attachment inclusion explicitly. POP3 download allowed via RETR; strip unavailable. Gmail mutation semantics explicitly distinguish label removal, archive, Trash and permanent delete. No global EXPUNGE fallback if it could delete unrelated marked messages. Default read-only persists across reconnects unless user explicitly unlocks again.

### P2 — mailbox intelligence

Storage analyser by folder/label, sender, year, size, MIME type; sorted bars/treemap; click to filter. Quick (sizes/count), standard (headers), deep (MIME structures or POP3 downloads). Show scan completeness, unknown values and actual bytes transferred. Logical folder size, unique message size, quota and estimated reclaimable bytes separate; no double counting Gmail. Advanced filter grammar with typed AST, AND/OR/NOT, size/age/sender/subject/attachment fields; parse units unambiguously, dates/timezone semantics documented. Three-valued evaluation match/no match/unknown; no destructive action on unknown. Query planner cheap predicates first, IMAP server SEARCH when semantics match, local post-filter when needed, POP3 LIST → TOP → RETR only after user approval for costly downloads. Explicit plan with candidate counts/estimated transfer. IMAP searches can differ in charset, case and date semantics; verify equivalence. Cancellation and partial results.

### P3 — archive and attachment stripping

Independent incremental backups, never sync remote deletion to local archive or vice versa. Raw EML content-addressed storage (SHA-256), folder memberships and dates/flags/UIDVALIDITY in rebuildable metadata; MBOX import/export; integrity verification; selective restore; journaled recovery. No Message-ID-only dedup. Backup manifests must preserve associations and allow database rebuild. Per-email “Download & strip” (selected/all) only with write unlock and explicit confirmation. Sequence: fetch original raw EML → persist verified recovery copy → export selected attachments successfully → construct replacement with text stub → append preserving supported INTERNALDATE/flags/metadata → verify replacement identity/content → remove original with targeted safe operation → journal outcomes. No original deletion on partial failure; interrupted APPEND may create duplicates, reconcile before retry. Skip signed/encrypted messages by default; rewriting invalidates signatures and changes identity, Gmail labels/thread behavior may change. Do not promise exact restoration of UIDs or server-specific metadata. Recovery archive is user-owned, not private cleanup. Preview estimated size savings, not guaranteed quota reclamation. Bulk strip only after single-message workflow proven. POP3 has no remote replacement capability; never emulate strip by deleting the original.

### P4 — public readiness

OAuth consent/refresh and provider verification, Microsoft 365 support, additional architectures, signed installers/archives where needed, security review, fuzz MIME/protocol parsers, broader interoperability, documentation and stable archive/CLI contracts. No public OAuth secrets in source. Public authentication compatibility depends on provider policy. Preserve lightweight constraints throughout.

## 13. Licence and governance

Use MPL-2.0 for project-owned source. Put unmodified official licence text in LICENSE (https://www.mozilla.org/MPL/2.0/); Cargo package metadata `license = "MPL-2.0"` or workspace inheritance. Add SPDX-License-Identifier: MPL-2.0 / appropriate MPL Exhibit A source notice to project-owned files, preserving third-party notices. Do not fabricate copyright owner or year; ask owner or use neutral attribution until supplied. Do not relicense third-party code. MPL file-level copyleft generally requires distributed covered source modifications to remain available under MPL; permits proprietary larger works under conditions. Commercial use allowed. Review all dependency licences and redistribution obligations including fonts/icons, native libraries and generated notices. Do not assume every transitive dependency is MIT/Apache. No CLA by default; document contribution licensing and optionally DCO after owner decision. Include SECURITY.md with private vulnerability reporting instructions once a channel is set; do not invent contact address. This is engineering guidance, not a legal opinion.

## 14. Open decisions and risks

- Rust/egui final selection depends on P0 benchmarks and maintainability. If failure, compare Go/Gio or alternate Rust GUI with same workload before switching. No benchmark data exists yet.
- IMAP adapter selection, truly bounded literal/attachment streaming and Gmail extension exposure need technical spikes.
- Exact toolchain/crate versions, runner labels and OS dependency packages intentionally unpinned in this document; implementation must verify and pin them.
- Standard/portable persistent vault format, OAuth registration, application name, minimum OS support, final packaging/signing and public distribution are deferred.
- Private mode guarantees only app-controlled behavior, not forensic erasure or OS/network anonymity.
- Gmail real account tests require eligible app password and explicit manual consent; CI synthetic tests do not prove real provider behavior.
- GUI toolkit platform dependencies limit universal USB portability; portable means no application installer and no required admin access on supported compatible systems, not every OS version.
- No remote repository URL, existing repository contents, credentials or actual runner access supplied. Do not invent them. CI workflows can be created but execution must be independently verified.

## 15. First prompt to give Codex

> Read AGENTS.md in full. Implement P0.0 only. Inspect the existing repository and git status first. If empty, scaffold the three-crate Rust workspace with minimal shared core, CLI and egui GUI, MPL-2.0 licence and contributor documentation. Verify current stable toolchain and dependency APIs; pin toolchain and commit-ready lockfile. Create cross-platform GitHub Actions validation and artifact workflows with least privileges and native runners, no real secrets, and document how I can download artifacts and work from different OSes. Run all available local checks, report exact results and any unverified CI steps. Update docs/STATUS.md and document decisions. Explain the Rust structure and commands for an experienced programmer new to Rust. Do not implement mail networking, OAuth, destructive operations or later milestones yet. Do not push or publish without permission.

### Definition of done for every Codex task

- Requested scope implemented, unnecessary changes avoided.
- Tests added for new behavior, commands and observed results listed.
- Formatting/lint/build checked or explicitly marked not run.
- Security/privacy assumptions and failure cases documented.
- `docs/STATUS.md` updated, next milestone identified.
- Concise explanation of new Rust concepts and review instructions.
- No secrets, real mail, generated build binaries or unauthorized remote actions.
