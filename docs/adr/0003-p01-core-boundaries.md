<!-- SPDX-License-Identifier: MPL-2.0 -->
# ADR 0003: P0.1 identities, policy and session paths

Status: accepted for P0.1, 2026-11-29.

Keep the core independent of GUI, CLI and networking. Use account-scoped newtypes and locators instead of strings shared between protocols. POP3 message numbers include a session epoch because reconnecting invalidates their meaning; IMAP locators include UIDVALIDITY. Gmail's `X-GM-MSGID` is a separate unsigned 64-bit identity, while labels remain associations. No deduplicated storage calculation is claimed yet.

Use a single immutable read-only policy in each P0 session. The session checks operations before an adapter can receive them, and the adapter interface has no write request. This gives later protocol adapters one safety boundary to preserve. Test-only mocks exercise the same path without sockets or credentials.

Resolve standard, portable and private data paths without creating files. Private mode returns no persistent root; session close currently performs no file deletion. Explicit exports stay user-owned. Defer encrypted temporary storage until P0.6 unless an earlier feature needs it.

Use only the standard library for these boundaries. An OS-directory crate, database, keyring, OAuth client and asynchronous runtime would add dependencies before P0.1 needs them. Revisit platform path details when actual persistence is implemented; current resolution is a tested policy, not a persistence feature.
