<!-- SPDX-License-Identifier: MPL-2.0 -->
# P0.1 core architecture

The workspace still has three crates. `mailscalpel-core` owns account-scoped identities, capabilities, errors, session paths and the read-only operation gate. The CLI and egui GUI depend on it but still start disconnected. No real protocol adapter, credential store or network job exists.

| Core module | Boundary established in P0.1 |
| --- | --- |
| `model` | Opaque local account ID; mailbox ID; IMAP UID plus UIDVALIDITY; POP3 message number plus session epoch and optional UIDL; Gmail 64-bit message ID; MIME part path for attachment identity. Unknown metadata is `Option`, not zero or false. Header Date and IMAP INTERNALDATE stay separate. |
| `provider`, `capability` | Generic IMAP, generic POP3 and Gmail-IMAP provider identities. IMAP and POP3 capabilities have separate types; support can be unknown, advertised, verified or unsupported. Choosing Gmail does not grant `X-GM-EXT-1`. |
| `policy`, `session`, `source` | Every `Session` has an immutable `ReadOnlyPolicy`. `perform` rejects remote mutations before calling `MailboxSource`; the adapter trait accepts only read operations. The lifecycle is disconnected → ready → closed, with account/protocol checks on entry. |
| `paths` | Pure platform-aware path resolution. Private mode returns no app-managed data root; explicit absolute `--data-dir` overrides a marker, while an explicit portable flag conflicts with it. `portable.flag` is beside the executable, or beside the `.app` bundle on macOS. No directory is created by resolution. |
| `auth` | Password, app-password and future OAuth method labels; credentials are acquired on demand and separated from account configuration. `Debug` redacts secrets and sensitive account fields. No login or token flow is implemented. |
| `mock` | In-memory IMAP, POP3 and Gmail fixtures with synthetic text only. Gmail's three folder entries refer to one logical `X-GM-MSGID`; unique storage accounting waits for P0.4. |

`Session::close` currently changes state and owns no files to delete. Explicit user exports are outside session cleanup and survive closing. Private mode uses memory only at this milestone; authenticated temporary storage is deferred until a concrete need exists. No file shredding or forensic-erasure guarantee exists.

In Rust, `AccountId`, `MailboxId` and locator structs are distinct types, so a POP3 message number cannot accidentally be used as an IMAP UID. `NonZeroU32` and `NonZeroU64` make zero invalid for UIDs and session-local numbers at the type level. `Option<T>` represents absent or unknown metadata; `Result<T, CoreError>` forces callers to handle invalid identities, paths and safety refusals. `&mut` in the adapter trait lends temporary exclusive access to a mock's operation record without copying the whole source. `MailboxSource` is a trait only at the protocol boundary; the rest uses concrete structs and enums. There are no explicit lifetimes, async channels or cancellation machinery yet.

The `Secret` wrapper clears its owned byte vector on drop as a best effort and never prints the bytes through `Debug`. Rust and the operating system cannot guarantee that copies, swap or crash dumps contain no trace. No credential is written to disk in P0.1.
