<!-- SPDX-License-Identifier: MPL-2.0 -->
# ADR 0004: P0.2 read-only IMAP adapter

Status: accepted for P0.2 after [native validation](https://github.com/spradeep/mailscalpel/actions/runs/46232216216) (2026-11-29).

## Decision

Use [`async-imap` 0.12.0](https://docs.rs/async-imap/0.12.0/async_imap/) with its Tokio runtime feature, Tokio 1.53.3, `tokio-rustls` 0.26.4 and Rustls 0.23.46 using the ring provider. Load native certificate roots and allow an explicit additional CA only for local synthetic tests. The core adapter exposes fixed read operations, never the library's unrestricted command method. Login follows verified implicit TLS or a required, verified STARTTLS upgrade. P0.2 uses `EXAMINE`, UID operations and `BODY.PEEK` exclusively for content. A transport read budget limits each response; raw EML is fetched in 64 KiB partial requests and written to the caller's sink before the next request.

The core owns the immutable read-only policy. The CLI only invokes that core adapter and prompts for a password on a TTY. OAuth remains an abstraction without a live login path. Upstream `async-imap` emits raw wire bytes at `log::trace!`, including LOGIN and FETCH data; the workspace enables `log/max_level_debug` to compile out trace calls. This globally disables trace-level `log` output for the current prototype. Core errors discard upstream error text rather than forwarding it.

## Evaluation

| Candidate | Findings | Decision |
| --- | --- | --- |
| [`async-imap` 0.12.0](https://docs.rs/crate/async-imap/0.12.0) | Mature async client lineage, actively maintained, IMAP4rev1 parser, Tokio feature, `EXAMINE`, UID FETCH/SEARCH, LIST/SPECIAL-USE and Gmail extension fields. Caller supplies TLS stream. FETCH yields parsed `Fetch` values **after** a full literal has been buffered; async alone does not establish bounded memory. MIT OR Apache-2.0 licence, compatible with MPL-2.0 redistribution. The crate declares Rust 1.88, below the pinned 1.100.1. | Selected with explicit I/O budgets and partial FETCH. |
| [`io-imap` 0.8.1](https://docs.rs/io-imap/0.8.1/io_imap/) | Pimalaya's newer I/O-free coroutine architecture has true `BodyChunk` streaming and built-in TLS/session-open flows, broad RFC modules and Gmail capability hooks. The standard client is blocking; a Tokio pump would need additional integration and validation. The pre-1.0 API and 0.8 series are newer. Its MIT OR Apache-2.0 licensing is MPL-2.0-compatible. Its streaming design is promising if partial FETCH on deployed servers proves unreliable. | Revisit after the P0.2 spike; do not add a second protocol stack now. |

`async-imap`'s parser can retain a whole response. This adapter's read budget is enforced below that parser, including when a server announces a literal larger than requested. The budget caps cumulative socket bytes for a command, and a timed or cancelled command drops the entire connection rather than reusing a possibly desynchronized parser. A `UID SEARCH ALL` response is bounded to 8 MiB; metadata FETCH uses batches of at most 100 UIDs. This bounds memory for the current prototype but can reject very large mailboxes until progressive UID discovery is added. A successful 50 MiB raw transfer is evidence for bounded raw EML only; decoded MIME attachment streaming must be proved separately before claiming that capability.

## Limits and follow-up

- Rustls verifies certificate chains and hostnames; no certificate bypass or plaintext login exists. Native roots may not contain a private enterprise CA. Diagnostic CLI has no custom-CA argument.
- IMAP4rev1 mailbox naming and `LIST` output are handled by the selected parser. Real provider interoperability, unusual mailbox encoding and unsolicited UIDVALIDITY changes need broader testing. A stale locator is rejected when a mailbox is re-examined with changed UIDVALIDITY.
- The P0.2 preview is a bounded UTF-8 lossy rendering of `BODY.PEEK[TEXT]` and does not yet decode MIME transfer encodings or HTML. The full text-only preview belongs to P0.5.
- Current raw export uses server partial ranges. Some servers may return a shorter chunk before EOF; the adapter must validate completeness against the selected message size or continue until an empty range before claiming full export. The synthetic test covers this distinction.
- `io-imap` remains an alternative if the partial-range approach fails interoperability or performance tests. No IMAP parser is implemented from scratch.
- Dependency/licence/advisory verification uses the existing `cargo-deny` and `cargo-about` CI gates. Tokio 1.53.3 replaces 1.53.1 to address RUSTSEC-2026-0386. `chrono` and `pin-utils` are transitive dependencies of `async-imap` with informational unmaintained advisories and no patched versions; `deny.toml` has two individually reasoned exceptions with a 2027-02-28 review date. Vulnerability scanning remains active. The new Rustls version is selected to include upstream 2026 security fixes; see [Rustls release metadata](https://docs.rs/crate/rustls/0.23.46).
