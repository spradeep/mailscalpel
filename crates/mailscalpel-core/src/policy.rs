// SPDX-License-Identifier: MPL-2.0
//! The P0 remote-operation gate, independent of either frontend.

use crate::{
    error::CoreError,
    model::{MailboxId, MessageLocator},
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ReadOperation {
    ListMailboxes,
    ListMessages(MailboxId),
    PreviewText(MessageLocator),
}

impl ReadOperation {
    pub fn account(&self) -> Option<crate::model::AccountId> {
        match self {
            Self::ListMailboxes => None,
            Self::ListMessages(mailbox) => Some(mailbox.account()),
            Self::PreviewText(locator) => Some(locator.account()),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RemoteMutation {
    ImapStore,
    ImapAppend,
    ImapMove,
    ImapCopy,
    ImapExpunge,
    ImapClose,
    ImapMailboxManagement,
    Pop3Delete,
}

impl RemoteMutation {
    pub const fn name(self) -> &'static str {
        match self {
            Self::ImapStore => "IMAP STORE",
            Self::ImapAppend => "IMAP APPEND",
            Self::ImapMove => "IMAP MOVE",
            Self::ImapCopy => "IMAP COPY",
            Self::ImapExpunge => "IMAP EXPUNGE",
            Self::ImapClose => "IMAP CLOSE",
            Self::ImapMailboxManagement => "IMAP mailbox management",
            Self::Pop3Delete => "POP3 DELE",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RemoteOperation {
    Read(ReadOperation),
    Mutation(RemoteMutation),
}

/// P0 has no unlock constructor: every session uses this immutable policy.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ReadOnlyPolicy;

impl ReadOnlyPolicy {
    pub fn authorize(self, operation: &RemoteOperation) -> Result<(), CoreError> {
        match operation {
            RemoteOperation::Read(_) => Ok(()),
            RemoteOperation::Mutation(mutation) => {
                Err(CoreError::ReadOnlyViolation(mutation.name()))
            }
        }
    }
}
