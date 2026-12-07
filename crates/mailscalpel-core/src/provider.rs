// SPDX-License-Identifier: MPL-2.0
//! Provider identity describes expected semantics, never server capability proof.

use crate::{
    error::CoreError,
    model::{GmailMessageId, MessageSummary, Protocol},
};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProviderKind {
    GenericImap,
    GenericPop3,
    GmailImap,
}

impl ProviderKind {
    pub const fn protocol(self) -> Protocol {
        match self {
            Self::GenericImap | Self::GmailImap => Protocol::Imap,
            Self::GenericPop3 => Protocol::Pop3,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GmailAccountingCompleteness {
    Complete,
    Partial,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GmailLabelAccounting {
    pub label: String,
    pub entry_count: usize,
    pub known_bytes: Option<u64>,
    pub missing_size_count: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GmailStorageSummary {
    pub logical_entry_count: usize,
    pub logical_bytes: Option<u64>,
    pub unique_message_count: Option<usize>,
    pub unique_message_bytes: Option<u64>,
    pub missing_identity_count: usize,
    pub missing_size_count: usize,
    pub completeness: GmailAccountingCompleteness,
    pub labels: Vec<GmailLabelAccounting>,
}

/// Accounts for Gmail folder entries separately from unique X-GM-MSGID values.
/// Missing IDs and sizes remain explicit; they are never invented or deduplicated.
pub fn gmail_storage(messages: &[MessageSummary]) -> Result<GmailStorageSummary, CoreError> {
    if messages.is_empty() {
        return Ok(GmailStorageSummary {
            logical_entry_count: 0,
            logical_bytes: Some(0),
            unique_message_count: Some(0),
            unique_message_bytes: Some(0),
            missing_identity_count: 0,
            missing_size_count: 0,
            completeness: GmailAccountingCompleteness::Complete,
            labels: Vec::new(),
        });
    }

    let account = messages[0].locator.account();
    let mut logical_bytes = Some(0_u64);
    let mut missing_identity_count = 0;
    let mut missing_size_count = 0;
    let mut unique_sizes: HashMap<GmailMessageId, Option<u64>> = HashMap::new();
    let mut size_conflict = false;
    let mut labels: HashMap<String, (usize, Option<u64>, usize)> = HashMap::new();

    for message in messages {
        if message.locator.account() != account || message.locator.protocol() != Protocol::Imap {
            return Err(CoreError::InvalidIdentity("Gmail accounting row"));
        }
        match message.size_bytes {
            Some(size) => {
                if let Some(total) = logical_bytes {
                    logical_bytes = total.checked_add(size);
                }
            }
            None => {
                missing_size_count += 1;
                logical_bytes = None;
            }
        }

        let Some(gmail) = message.gmail() else {
            missing_identity_count += 1;
            continue;
        };
        if gmail.message_id.account != account {
            return Err(CoreError::InvalidIdentity("Gmail accounting identity"));
        }
        let unique = unique_sizes.entry(gmail.message_id).or_insert(None);
        if let Some(size) = message.size_bytes {
            match unique {
                Some(current) if *current != size => size_conflict = true,
                Some(_) => {}
                None => *unique = Some(size),
            }
        }

        for label in &gmail.labels {
            if label.is_empty() {
                continue;
            }
            let (entry_count, bytes, missing) =
                labels.entry(label.clone()).or_insert((0, Some(0), 0));
            *entry_count += 1;
            match message.size_bytes {
                Some(size) => {
                    if let Some(total) = *bytes {
                        *bytes = total.checked_add(size);
                    }
                }
                None => {
                    *missing += 1;
                    *bytes = None;
                }
            }
        }
    }

    let unique_message_count = if missing_identity_count == 0 {
        Some(unique_sizes.len())
    } else {
        None
    };
    let unique_message_bytes =
        if missing_identity_count == 0 && missing_size_count == 0 && !size_conflict {
            let mut total = Some(0_u64);
            for size in unique_sizes.values() {
                let Some(size) = size else {
                    total = None;
                    break;
                };
                if let Some(current) = total {
                    total = current.checked_add(*size);
                }
            }
            total
        } else {
            None
        };

    let mut label_accounting = labels
        .into_iter()
        .map(
            |(label, (entry_count, known_bytes, missing))| GmailLabelAccounting {
                label,
                entry_count,
                known_bytes,
                missing_size_count: missing,
            },
        )
        .collect::<Vec<_>>();
    label_accounting.sort_by(|left, right| left.label.cmp(&right.label));

    let completeness = if missing_identity_count == 0
        && missing_size_count == 0
        && !size_conflict
        && logical_bytes.is_some()
        && unique_message_bytes.is_some()
    {
        GmailAccountingCompleteness::Complete
    } else {
        GmailAccountingCompleteness::Partial
    };

    Ok(GmailStorageSummary {
        logical_entry_count: messages.len(),
        logical_bytes,
        unique_message_count,
        unique_message_bytes,
        missing_identity_count,
        missing_size_count,
        completeness,
        labels: label_accounting,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{
        AccountId, GmailMessageId, GmailMetadata, ImapLocator, MailboxId, MessageLocator,
    };
    use std::num::NonZeroU32;

    fn account() -> AccountId {
        AccountId::new(77).unwrap()
    }

    fn gmail_row(
        account: AccountId,
        uid: u32,
        gmail_id: Option<u64>,
        size: Option<u64>,
        labels: &[&str],
    ) -> MessageSummary {
        let mailbox = MailboxId::new(account, format!("Folder-{uid}")).unwrap();
        let mut message = MessageSummary::new(MessageLocator::Imap(ImapLocator {
            mailbox,
            uid_validity: NonZeroU32::MIN,
            uid: NonZeroU32::new(uid).unwrap(),
        }));
        message.size_bytes = size;
        if let Some(gmail_id) = gmail_id {
            message
                .set_gmail(GmailMetadata {
                    message_id: GmailMessageId {
                        account,
                        value: gmail_id,
                    },
                    thread_id: None,
                    labels: labels.iter().map(|label| (*label).to_owned()).collect(),
                })
                .unwrap();
        }
        message
    }

    #[test]
    fn gmail_storage_deduplicates_above_javascript_safe_integer_and_tracks_labels() {
        let account = account();
        let id = 9_007_199_254_740_993;
        let rows = vec![
            gmail_row(
                account,
                1,
                Some(id),
                Some(10 * 1024 * 1024),
                &["Inbox", "日本語"],
            ),
            gmail_row(
                account,
                2,
                Some(id),
                Some(10 * 1024 * 1024),
                &["Important", "日本語"],
            ),
            gmail_row(account, 3, Some(id), Some(10 * 1024 * 1024), &["All Mail"]),
        ];

        let summary = gmail_storage(&rows).unwrap();
        assert_eq!(summary.logical_entry_count, 3);
        assert_eq!(summary.logical_bytes, Some(30 * 1024 * 1024));
        assert_eq!(summary.unique_message_count, Some(1));
        assert_eq!(summary.unique_message_bytes, Some(10 * 1024 * 1024));
        assert_eq!(summary.completeness, GmailAccountingCompleteness::Complete);
        assert_eq!(summary.labels.len(), 4);
        assert_eq!(
            summary
                .labels
                .iter()
                .find(|label| label.label == "日本語")
                .unwrap()
                .entry_count,
            2
        );
    }

    #[test]
    fn gmail_storage_marks_missing_identity_and_size_as_partial() {
        let account = account();
        let rows = vec![
            gmail_row(account, 1, Some(42), Some(100), &["Inbox"]),
            gmail_row(account, 2, None, Some(200), &["Inbox"]),
            gmail_row(account, 3, Some(43), None, &["All Mail"]),
        ];

        let summary = gmail_storage(&rows).unwrap();
        assert_eq!(summary.logical_entry_count, 3);
        assert_eq!(summary.logical_bytes, None);
        assert_eq!(summary.unique_message_count, None);
        assert_eq!(summary.unique_message_bytes, None);
        assert_eq!(summary.missing_identity_count, 1);
        assert_eq!(summary.missing_size_count, 1);
        assert_eq!(summary.completeness, GmailAccountingCompleteness::Partial);
    }

    #[test]
    fn gmail_storage_rejects_cross_account_rows() {
        let rows = vec![gmail_row(account(), 1, Some(42), Some(100), &["Inbox"])];
        let other = AccountId::new(78).unwrap();
        let mut cross_account = rows;
        match &mut cross_account[0].locator {
            MessageLocator::Imap(locator) => {
                locator.mailbox = MailboxId::new(other, "Inbox".to_owned()).unwrap();
            }
            MessageLocator::Pop3(_) => {}
        }
        assert_eq!(
            gmail_storage(&cross_account),
            Err(CoreError::InvalidIdentity("Gmail accounting identity"))
        );
    }
}
