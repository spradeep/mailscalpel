// SPDX-License-Identifier: MPL-2.0
//! Deterministic in-memory protocol fixtures; never opens a socket.

use crate::{
    capability::{Capabilities, Capability, ImapCapabilities, Pop3Capabilities},
    error::CoreError,
    model::{
        AccountId, GmailMessageId, GmailMetadata, ImapLocator, MailboxId, MessageLocator,
        MessageSummary, Pop3Locator, Protocol,
    },
    policy::ReadOperation,
    source::{MailboxSource, ReadResponse},
};
use std::num::{NonZeroU32, NonZeroU64};

#[derive(Clone, Default)]
pub struct MockFixture {
    pub mailboxes: Vec<MailboxId>,
    pub messages: Vec<MessageSummary>,
    pub previews: Vec<(MessageLocator, String)>,
}

impl std::fmt::Debug for MockFixture {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("MockFixture")
            .field("mailbox_count", &self.mailboxes.len())
            .field("message_count", &self.messages.len())
            .field("preview_count", &self.previews.len())
            .finish()
    }
}

#[derive(Clone, Debug)]
struct MockStore {
    account: AccountId,
    protocol: Protocol,
    capabilities: Capabilities,
    fixture: MockFixture,
    operations: Vec<ReadOperation>,
}

impl MockStore {
    fn new(
        account: AccountId,
        protocol: Protocol,
        capabilities: Capabilities,
        fixture: MockFixture,
    ) -> Result<Self, CoreError> {
        if capabilities.protocol() != protocol {
            return Err(CoreError::CapabilityMismatch("mock protocol"));
        }
        if fixture
            .mailboxes
            .iter()
            .any(|mailbox| mailbox.account() != account)
            || fixture.messages.iter().any(|message| {
                message.locator.account() != account || message.locator.protocol() != protocol
            })
            || fixture
                .previews
                .iter()
                .any(|(locator, _)| locator.account() != account || locator.protocol() != protocol)
        {
            return Err(CoreError::InvalidIdentity(
                "mock fixture account or protocol",
            ));
        }
        Ok(Self {
            account,
            protocol,
            capabilities,
            fixture,
            operations: Vec::new(),
        })
    }

    fn read(&mut self, operation: ReadOperation) -> Result<ReadResponse, CoreError> {
        let response = match &operation {
            ReadOperation::ListMailboxes => ReadResponse::Mailboxes(self.fixture.mailboxes.clone()),
            ReadOperation::ListMessages(mailbox) => {
                if !self.fixture.mailboxes.contains(mailbox) {
                    return Err(CoreError::InvalidIdentity("mock mailbox"));
                }
                let messages = self
                    .fixture
                    .messages
                    .iter()
                    .filter(|message| match &message.locator {
                        MessageLocator::Imap(locator) => &locator.mailbox == mailbox,
                        MessageLocator::Pop3(_) => true,
                    })
                    .cloned()
                    .collect();
                ReadResponse::Messages(messages)
            }
            ReadOperation::PreviewText(locator) => {
                if locator.account() != self.account || locator.protocol() != self.protocol {
                    return Err(CoreError::InvalidIdentity("mock message"));
                }
                if self.protocol == Protocol::Pop3 {
                    self.capabilities.require_verified(Capability::Pop3Top)?;
                }
                let text = self
                    .fixture
                    .previews
                    .iter()
                    .find(|(candidate, _)| candidate == locator)
                    .map(|(_, text)| text.clone())
                    .ok_or(CoreError::InvalidIdentity("mock preview"))?;
                ReadResponse::PreviewText(text)
            }
        };
        self.operations.push(operation);
        Ok(response)
    }
}

pub struct MockImap(MockStore);

impl MockImap {
    pub fn new(
        account: AccountId,
        capabilities: ImapCapabilities,
        fixture: MockFixture,
    ) -> Result<Self, CoreError> {
        Ok(Self(MockStore::new(
            account,
            Protocol::Imap,
            Capabilities::Imap(capabilities),
            fixture,
        )?))
    }

    pub fn operations(&self) -> &[ReadOperation] {
        &self.0.operations
    }
}

impl MailboxSource for MockImap {
    fn account(&self) -> AccountId {
        self.0.account
    }
    fn protocol(&self) -> Protocol {
        Protocol::Imap
    }
    fn capabilities(&self) -> Capabilities {
        self.0.capabilities
    }
    fn read(&mut self, operation: ReadOperation) -> Result<ReadResponse, CoreError> {
        self.0.read(operation)
    }
}

pub struct MockPop3(MockStore);

impl MockPop3 {
    pub fn new(
        account: AccountId,
        capabilities: Pop3Capabilities,
        fixture: MockFixture,
    ) -> Result<Self, CoreError> {
        Ok(Self(MockStore::new(
            account,
            Protocol::Pop3,
            Capabilities::Pop3(capabilities),
            fixture,
        )?))
    }

    pub fn operations(&self) -> &[ReadOperation] {
        &self.0.operations
    }
}

impl MailboxSource for MockPop3 {
    fn account(&self) -> AccountId {
        self.0.account
    }
    fn protocol(&self) -> Protocol {
        Protocol::Pop3
    }
    fn capabilities(&self) -> Capabilities {
        self.0.capabilities
    }
    fn read(&mut self, operation: ReadOperation) -> Result<ReadResponse, CoreError> {
        self.0.read(operation)
    }
}

pub fn synthetic_imap(account: AccountId) -> Result<MockFixture, CoreError> {
    let inbox = MailboxId::new(account, "Inbox".to_owned())?;
    let locator = MessageLocator::Imap(ImapLocator {
        mailbox: inbox.clone(),
        uid_validity: NonZeroU32::MIN,
        uid: NonZeroU32::MIN,
    });
    let mut message = MessageSummary::new(locator.clone());
    message.size_bytes = Some(1024);
    message.subject = Some("Synthetic example".to_owned());
    Ok(MockFixture {
        mailboxes: vec![inbox],
        messages: vec![message],
        previews: vec![(locator, "Synthetic plain-text preview".to_owned())],
    })
}

pub fn synthetic_pop3(account: AccountId) -> Result<MockFixture, CoreError> {
    let inbox = MailboxId::new(account, "Inbox".to_owned())?;
    let locator = MessageLocator::Pop3(Pop3Locator::new(
        account,
        NonZeroU64::MIN,
        NonZeroU32::MIN,
        Some("synthetic-uidl-1".to_owned()),
    )?);
    let mut message = MessageSummary::new(locator.clone());
    message.size_bytes = Some(2048);
    Ok(MockFixture {
        mailboxes: vec![inbox],
        messages: vec![message],
        previews: vec![(locator, "Synthetic POP3 preview".to_owned())],
    })
}

/// Three folder entries deliberately refer to one Gmail logical message.
pub fn synthetic_gmail(account: AccountId) -> Result<MockFixture, CoreError> {
    let mut fixture = MockFixture::default();
    let names = ["Inbox", "Important", "All Mail"];
    let gmail_id = GmailMessageId {
        account,
        value: 9_007_199_254_740_993,
    };
    for (index, name) in names.into_iter().enumerate() {
        let mailbox = MailboxId::new(account, name.to_owned())?;
        let uid =
            NonZeroU32::new(index as u32 + 1).ok_or(CoreError::InvalidIdentity("synthetic UID"))?;
        let locator = MessageLocator::Imap(ImapLocator {
            mailbox: mailbox.clone(),
            uid_validity: NonZeroU32::MIN,
            uid,
        });
        let mut message = MessageSummary::new(locator.clone());
        message.size_bytes = Some(10 * 1024 * 1024);
        message.set_gmail(GmailMetadata {
            message_id: gmail_id,
            thread_id: None,
            labels: names.iter().map(|label| (*label).to_owned()).collect(),
        })?;
        fixture.mailboxes.push(mailbox);
        fixture.messages.push(message);
        fixture
            .previews
            .push((locator, "Synthetic Gmail preview".to_owned()));
    }
    Ok(fixture)
}

/// Synthetic Gmail rows with missing extension metadata.
/// This fixture is for proving that accounting stays partial rather than inventing IDs.
pub fn synthetic_gmail_partial(account: AccountId) -> Result<MockFixture, CoreError> {
    let inbox = MailboxId::new(account, "Inbox".to_owned())?;
    let with_id = MessageSummary::new(MessageLocator::Imap(ImapLocator {
        mailbox: inbox.clone(),
        uid_validity: NonZeroU32::MIN,
        uid: NonZeroU32::MIN,
    }));
    let mut with_id = with_id;
    with_id.size_bytes = Some(100);
    with_id.set_gmail(GmailMetadata {
        message_id: GmailMessageId {
            account,
            value: 9_007_199_254_740_993,
        },
        thread_id: None,
        labels: vec!["Inbox".to_owned(), "日本語".to_owned()],
    })?;

    let missing_id = MessageSummary::new(MessageLocator::Imap(ImapLocator {
        mailbox: inbox.clone(),
        uid_validity: NonZeroU32::MIN,
        uid: NonZeroU32::new(2).ok_or(CoreError::InvalidIdentity("synthetic UID"))?,
    }));

    let mut missing_size = MessageSummary::new(MessageLocator::Imap(ImapLocator {
        mailbox: inbox.clone(),
        uid_validity: NonZeroU32::MIN,
        uid: NonZeroU32::new(3).ok_or(CoreError::InvalidIdentity("synthetic UID"))?,
    }));
    missing_size.set_gmail(GmailMetadata {
        message_id: GmailMessageId { account, value: 43 },
        thread_id: None,
        labels: vec!["All Mail".to_owned()],
    })?;

    Ok(MockFixture {
        mailboxes: vec![inbox],
        messages: vec![with_id, missing_id, missing_size],
        previews: Vec::new(),
    })
}
