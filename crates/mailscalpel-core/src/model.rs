// SPDX-License-Identifier: MPL-2.0
//! Account-scoped identifiers and partial mailbox metadata.

use crate::{auth::AuthMethod, error::CoreError, provider::ProviderKind};
use std::{
    fmt,
    num::{NonZeroU32, NonZeroU64},
};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Protocol {
    Imap,
    Pop3,
}

/// Opaque local ID. Creation of unpredictable IDs is deferred with persistence.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct AccountId(u128);

impl AccountId {
    pub fn new(value: u128) -> Result<Self, CoreError> {
        if value == 0 {
            return Err(CoreError::InvalidIdentity("account"));
        }
        Ok(Self(value))
    }

    pub const fn value(self) -> u128 {
        self.0
    }
}

pub struct AccountConfig {
    id: AccountId,
    protocol: Protocol,
    provider: ProviderKind,
    host: String,
    port: u16,
    username: String,
    display_name: String,
    auth_method: AuthMethod,
}

impl AccountConfig {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: AccountId,
        protocol: Protocol,
        provider: ProviderKind,
        host: String,
        port: u16,
        username: String,
        display_name: String,
        auth_method: AuthMethod,
    ) -> Result<Self, CoreError> {
        if provider.protocol() != protocol {
            return Err(CoreError::InvalidAccount("provider protocol"));
        }
        if host.trim().is_empty() {
            return Err(CoreError::InvalidAccount("host"));
        }
        if port == 0 {
            return Err(CoreError::InvalidAccount("port"));
        }
        if username.trim().is_empty() {
            return Err(CoreError::InvalidAccount("username"));
        }
        Ok(Self {
            id,
            protocol,
            provider,
            host,
            port,
            username,
            display_name,
            auth_method,
        })
    }

    pub const fn id(&self) -> AccountId {
        self.id
    }
    pub const fn protocol(&self) -> Protocol {
        self.protocol
    }
    pub const fn provider(&self) -> ProviderKind {
        self.provider
    }
    pub fn host(&self) -> &str {
        &self.host
    }
    pub const fn port(&self) -> u16 {
        self.port
    }
    pub fn username(&self) -> &str {
        &self.username
    }
    pub fn display_name(&self) -> &str {
        &self.display_name
    }
    pub const fn auth_method(&self) -> AuthMethod {
        self.auth_method
    }
}

impl fmt::Debug for AccountConfig {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("AccountConfig")
            .field("id", &self.id)
            .field("protocol", &self.protocol)
            .field("provider", &self.provider)
            .field("host", &"[redacted]")
            .field("username", &"[redacted]")
            .field("display_name", &"[redacted]")
            .field("auth_method", &self.auth_method)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Eq, Hash, PartialEq)]
pub struct MailboxId {
    account: AccountId,
    name: String,
}

impl fmt::Debug for MailboxId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("MailboxId")
            .field("account", &self.account)
            .field("name", &"[redacted]")
            .finish()
    }
}

impl MailboxId {
    pub fn new(account: AccountId, name: String) -> Result<Self, CoreError> {
        if name.is_empty() {
            return Err(CoreError::InvalidIdentity("mailbox"));
        }
        Ok(Self { account, name })
    }

    pub const fn account(&self) -> AccountId {
        self.account
    }
    pub fn name(&self) -> &str {
        &self.name
    }
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct ImapLocator {
    pub mailbox: MailboxId,
    pub uid_validity: NonZeroU32,
    pub uid: NonZeroU32,
}

#[derive(Clone, Eq, Hash, PartialEq)]
pub struct Pop3Locator {
    account: AccountId,
    /// Changes on reconnect; message numbers cannot be reused across sessions.
    session_epoch: NonZeroU64,
    message_number: NonZeroU32,
    uidl: Option<String>,
}

impl fmt::Debug for Pop3Locator {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Pop3Locator")
            .field("account", &self.account)
            .field("session_epoch", &self.session_epoch)
            .field("message_number", &self.message_number)
            .field("uidl", &self.uidl.as_ref().map(|_| "[redacted]"))
            .finish()
    }
}

impl Pop3Locator {
    pub fn new(
        account: AccountId,
        session_epoch: NonZeroU64,
        message_number: NonZeroU32,
        uidl: Option<String>,
    ) -> Result<Self, CoreError> {
        if uidl.as_ref().is_some_and(String::is_empty) {
            return Err(CoreError::InvalidIdentity("POP3 UIDL"));
        }
        Ok(Self {
            account,
            session_epoch,
            message_number,
            uidl,
        })
    }

    pub const fn account(&self) -> AccountId {
        self.account
    }
    pub const fn session_epoch(&self) -> NonZeroU64 {
        self.session_epoch
    }
    pub const fn message_number(&self) -> NonZeroU32 {
        self.message_number
    }
    pub fn uidl(&self) -> Option<&str> {
        self.uidl.as_deref()
    }
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub enum MessageLocator {
    Imap(ImapLocator),
    Pop3(Pop3Locator),
}

impl MessageLocator {
    pub fn account(&self) -> AccountId {
        match self {
            Self::Imap(locator) => locator.mailbox.account(),
            Self::Pop3(locator) => locator.account(),
        }
    }

    pub const fn protocol(&self) -> Protocol {
        match self {
            Self::Imap(_) => Protocol::Imap,
            Self::Pop3(_) => Protocol::Pop3,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct GmailMessageId {
    pub account: AccountId,
    pub value: u64,
}

impl GmailMessageId {
    /// Decimal text preserves all 64 bits when eventually consumed by JavaScript.
    pub fn decimal(self) -> String {
        self.value.to_string()
    }
}

#[derive(Clone, Eq, PartialEq)]
pub struct GmailMetadata {
    pub message_id: GmailMessageId,
    pub thread_id: Option<u64>,
    pub labels: Vec<String>,
}

impl fmt::Debug for GmailMetadata {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("GmailMetadata")
            .field("message_id", &self.message_id)
            .field("thread_id", &self.thread_id)
            .field("label_count", &self.labels.len())
            .finish()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MetadataCompleteness {
    SizeOnly,
    Headers,
    Structure,
}

#[derive(Clone, Eq, PartialEq)]
pub struct MessageSummary {
    pub locator: MessageLocator,
    pub size_bytes: Option<u64>,
    pub from: Option<String>,
    pub subject: Option<String>,
    /// Header Date and IMAP INTERNALDATE are intentionally separate.
    pub header_date: Option<String>,
    pub internal_date: Option<String>,
    pub read: Option<bool>,
    pub attachment_hint: Option<bool>,
    pub completeness: MetadataCompleteness,
    gmail: Option<GmailMetadata>,
}

impl fmt::Debug for MessageSummary {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("MessageSummary")
            .field("locator", &self.locator)
            .field("size_bytes", &self.size_bytes)
            .field("completeness", &self.completeness)
            .field("gmail", &self.gmail)
            .finish_non_exhaustive()
    }
}

impl MessageSummary {
    pub fn new(locator: MessageLocator) -> Self {
        Self {
            locator,
            size_bytes: None,
            from: None,
            subject: None,
            header_date: None,
            internal_date: None,
            read: None,
            attachment_hint: None,
            completeness: MetadataCompleteness::SizeOnly,
            gmail: None,
        }
    }

    pub fn set_gmail(&mut self, metadata: GmailMetadata) -> Result<(), CoreError> {
        if self.locator.protocol() != Protocol::Imap
            || self.locator.account() != metadata.message_id.account
        {
            return Err(CoreError::InvalidIdentity("Gmail message"));
        }
        self.gmail = Some(metadata);
        Ok(())
    }

    pub fn gmail(&self) -> Option<&GmailMetadata> {
        self.gmail.as_ref()
    }
}

/// A MIME part path identifies an attachment within one remote message.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct AttachmentId {
    message: MessageLocator,
    part_path: Vec<NonZeroU32>,
}

impl AttachmentId {
    pub fn new(message: MessageLocator, part_path: Vec<NonZeroU32>) -> Result<Self, CoreError> {
        if part_path.is_empty() {
            return Err(CoreError::InvalidIdentity("attachment part"));
        }
        Ok(Self { message, part_path })
    }

    pub fn message(&self) -> &MessageLocator {
        &self.message
    }
    pub fn part_path(&self) -> &[NonZeroU32] {
        &self.part_path
    }
}
