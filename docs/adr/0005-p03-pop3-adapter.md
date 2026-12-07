<!-- SPDX-License-Identifier: MPL-2.0 -->
# ADR 0005: P0.3 read-only POP3 adapter

Status: accepted for P0.3 implementation; native validation evidence is in [STATUS.md](../STATUS.md).

## Decision

Implement the small POP3 command and multiline response layer in `mailscalpel-core`, while reusing the existing Tokio runtime, Rustls, `tokio-rustls`, native certificate roots, account identities, secret wrapper and immutable read-only policy. No dependency or TLS stack is added. The adapter exposes fixed read methods only. Implicit TLS is the default; STLS must succeed before `USER` or `PASS` is sent. Both paths verify the certificate chain and hostname. `CAPA` is queried after connection and again after STLS and authentication, but an absent `CAPA` response does not prevent safe implicit TLS use. Optional `UIDL` and `TOP` support is verified when used.

`STAT`, `LIST` and `UIDL` provide Level 0 metadata. `TOP` provides Level 1 headers or bounded preview. Full `RETR` is Level 2, reserved for explicit callers or a separately permitted fallback when `TOP` is missing. The streaming parser handles POP3's dot-stuffed, CRLF-terminated multiline format incrementally. It awaits each caller-owned sink write before reading more; a cancelled, timed-out, malformed or incomplete response drops the connection. A successful `QUIT` is safe because this adapter never sends `DELE`.

## Evaluation

| Candidate | Assessment | Decision |
| --- | --- | --- |
| [`async-pop` 1.1.3](https://docs.rs/crate/async-pop/1.1.3) | Recent async POP3 crate with CAPA, STLS, TOP and UIDL support. Its documented `retr` result is `Bytes`, so a full message can be retained. Its feature/dependency list includes async-native-tls, an older async-rustls adapter, async-std and Tokio options. Adopting it would require proving a separate bounded streaming path and could add another TLS/runtime stack. | Rejected for this milestone. |
| [`hopf-pop3` 0.7.0](https://docs.rs/crate/hopf-pop3/0.7.0) | Recent async POP3 client with implicit TLS and STLS. The documented message callback receives whole-message bytes; its wider hopf-core/auth/dns/mailbox/telemetry stack is much larger than this read-only slice needs. | Rejected for this milestone. |
| [`rs-pop3` 1.0.8](https://docs.rs/crate/rs-pop3/1.0.8) | Synchronous client. It would require blocking a Tokio worker or adding a second concurrency boundary, and its streaming, STLS and parser limits would still need dedicated validation. | Rejected for this async adapter. |
| Dedicated fixed-command layer | [RFC 1939](https://www.rfc-editor.org/rfc/rfc1939) has a compact command set and precisely defined response framing; [RFC 2449](https://www.rfc-editor.org/rfc/rfc2449) adds CAPA and STLS. A fixed layer can make the 512-byte control-line and multiline framing limits explicit, stream RETR through a bounded buffer, and structurally omit `DELE`. It reuses existing dependencies and introduces no new third-party redistribution licence. | Selected, with synthetic transcript and TLS tests. |

## Safety and limits

POP3 message numbers are session-specific. Every connection receives a fresh session epoch, and the adapter rejects locators from another epoch. UIDL is retained only if the server supplies it; a message without UIDL has no fabricated durable identity. POP3 has no physical folders, read flags, server-side search, message replacement or selective MIME-part retrieval. The CLI's `INBOX` is a virtual single-mailbox view. No automatic `TOP` to `RETR` fallback occurs.

The parser limits control lines to 512 bytes and caps total response/output sizes. It accepts long message lines without buffering a whole line, removes exactly one leading dot from dot-stuffed lines, and reports a missing terminator or size mismatch as failure. `AsyncWrite` provides backpressure, but this does not by itself measure process peak memory; that needs a controlled P0.7 benchmark. The tests use a generated 50 MiB-plus payload, byte-for-byte destination verification and a transcript assertion that `DELE` is absent. Real provider interoperability remains untested.
