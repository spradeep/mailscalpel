<!-- SPDX-License-Identifier: MPL-2.0 -->
# ADR 0006: P0.4 Gmail identity and storage accounting

Status: accepted for P0.4, 2026-12-07.

## Decision

Keep Gmail accounting in `mailscalpel-core/provider.rs` and represent it independently of protocol locators. A Gmail message ID is account-scoped and remains a u64; JavaScript-facing output uses decimal text.

Count folder entries as logical entries and sum known entry sizes independently. Deduplicate only rows with a present, account-consistent `X-GM-MSGID`. Missing IDs or sizes make accounting partial. Never infer identity from RFC Message-ID or an IMAP UID.

Request Gmail FETCH attributes only when both the account is `GmailImap` and `X-GM-EXT-1` has been advertised or verified. Parse `X-GM-MSGID` and `X-GM-LABELS` through the pinned `async-imap` API. Thread ID remains `None` because the pinned `Fetch` API does not expose `X-GM-THRID`.

Label accounting is an association table, not folder identity. Labels and logical entries are included for synthetic extension and Unicode fixtures. No mutation semantics are introduced.

## Consequences

P0.4 proves deduplication and partial-state behavior with fixtures and synthetic protocol responses. It does not prove real provider behavior, Gmail fetch payloads beyond the pinned parser, or peak-memory storage accounting. P0.7 retains real-account and cross-platform interoperability checks.
