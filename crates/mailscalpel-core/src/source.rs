// SPDX-License-Identifier: MPL-2.0
//! Read-only adapter boundary shared by mock and future protocol adapters.

use crate::{
    capability::Capabilities,
    error::CoreError,
    model::{AccountId, MailboxId, MessageSummary, Protocol},
    policy::ReadOperation,
};

#[derive(Clone, Eq, PartialEq)]
pub enum ReadResponse {
    Mailboxes(Vec<MailboxId>),
    Messages(Vec<MessageSummary>),
    PreviewText(String),
}

impl std::fmt::Debug for ReadResponse {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Mailboxes(items) => formatter
                .debug_tuple("Mailboxes")
                .field(&items.len())
                .finish(),
            Self::Messages(items) => formatter
                .debug_tuple("Messages")
                .field(&items.len())
                .finish(),
            Self::PreviewText(_) => formatter.write_str("PreviewText([redacted])"),
        }
    }
}

/// Implementations receive only read requests after the core policy gate.
pub trait MailboxSource {
    fn account(&self) -> AccountId;
    fn protocol(&self) -> Protocol;
    fn capabilities(&self) -> Capabilities;
    fn read(&mut self, operation: ReadOperation) -> Result<ReadResponse, CoreError>;
}
