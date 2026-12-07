// SPDX-License-Identifier: MPL-2.0
use mailscalpel_core::{
    auth::{AuthMethod, Credential, CredentialSource, Secret},
    capability::{Capabilities, Capability, ImapCapabilities, Pop3Capabilities, Support},
    error::{CoreError, ProtocolError},
    mock::{
        MockImap, MockPop3, synthetic_gmail, synthetic_gmail_partial, synthetic_imap,
        synthetic_pop3,
    },
    model::{
        AccountConfig, AccountId, AttachmentId, GmailMessageId, GmailMetadata, ImapLocator,
        MailboxId, MessageLocator, MessageSummary, Pop3Locator, Protocol,
    },
    paths::{PathContext, Platform, SessionMode, SessionSettings, resolve_paths},
    policy::{ReadOnlyPolicy, ReadOperation, RemoteMutation, RemoteOperation},
    provider::{GmailAccountingCompleteness, ProviderKind, gmail_storage},
    session::{Session, SessionState},
    source::{MailboxSource, ReadResponse},
};
use std::{
    fs,
    num::{NonZeroU32, NonZeroU64},
    path::PathBuf,
    sync::atomic::{AtomicUsize, Ordering},
};

fn account_id(value: u128) -> AccountId {
    AccountId::new(value).unwrap()
}

fn account(id: AccountId, protocol: Protocol, provider: ProviderKind) -> AccountConfig {
    AccountConfig::new(
        id,
        protocol,
        provider,
        "synthetic.invalid".into(),
        993,
        "synthetic-user".into(),
        "Synthetic account".into(),
        AuthMethod::Password,
    )
    .unwrap()
}

fn context(platform: Platform) -> PathContext {
    let base = path_test_base();
    PathContext {
        platform,
        executable: base.join("portable").join("mailscalpel"),
        home: Some(base.join("home").join("synthetic")),
        xdg_data_home: Some(base.join("xdg").join("data")),
        windows_local_app_data: Some(base.join("windows").join("local")),
        portable_marker_present: false,
    }
}

fn path_test_base() -> PathBuf {
    std::env::temp_dir().join("mailscalpel-p01-paths")
}

#[test]
fn account_identity_is_opaque_and_provider_protocol_is_checked() {
    assert_eq!(
        AccountId::new(0),
        Err(CoreError::InvalidIdentity("account"))
    );
    let id = account_id(17);
    assert_eq!(id.value(), 17);
    assert!(matches!(
        AccountConfig::new(
            id,
            Protocol::Pop3,
            ProviderKind::GmailImap,
            "host".into(),
            995,
            "user".into(),
            "".into(),
            AuthMethod::OAuth2
        ),
        Err(CoreError::InvalidAccount("provider protocol"))
    ));
    let configured = account(id, Protocol::Imap, ProviderKind::GmailImap);
    let debug = format!("{configured:?}");
    assert!(!debug.contains("synthetic.invalid"));
    assert!(!debug.contains("synthetic-user"));
    assert!(!debug.contains("Synthetic account"));
}

#[test]
fn message_and_attachment_ids_keep_their_scope() {
    let first = account_id(1);
    let second = account_id(2);
    let mailbox = MailboxId::new(first, "Inbox".into()).unwrap();
    let imap = MessageLocator::Imap(ImapLocator {
        mailbox: mailbox.clone(),
        uid_validity: NonZeroU32::MIN,
        uid: NonZeroU32::MIN,
    });
    let other_account = MessageLocator::Imap(ImapLocator {
        mailbox: MailboxId::new(second, "Inbox".into()).unwrap(),
        uid_validity: NonZeroU32::MIN,
        uid: NonZeroU32::MIN,
    });
    assert_ne!(imap, other_account);
    let pop3 = MessageLocator::Pop3(
        Pop3Locator::new(first, NonZeroU64::MIN, NonZeroU32::MIN, None).unwrap(),
    );
    let reconnected = MessageLocator::Pop3(
        Pop3Locator::new(first, NonZeroU64::new(2).unwrap(), NonZeroU32::MIN, None).unwrap(),
    );
    assert_ne!(pop3, reconnected);
    assert_ne!(imap, pop3);
    assert!(AttachmentId::new(imap.clone(), vec![]).is_err());
    let attachment = AttachmentId::new(imap.clone(), vec![NonZeroU32::MIN]).unwrap();
    assert_eq!(attachment.message(), &imap);
    assert!(!format!("{mailbox:?}").contains("Inbox"));
    let unusual = MailboxId::new(first, "Projects/Δοκιμή".into()).unwrap();
    assert_eq!(unusual.name(), "Projects/Δοκιμή");
    let uidl = Pop3Locator::new(
        first,
        NonZeroU64::MIN,
        NonZeroU32::MIN,
        Some("synthetic-uidl".into()),
    )
    .unwrap();
    assert!(!format!("{uidl:?}").contains("synthetic-uidl"));
}

#[test]
fn gmail_ids_preserve_u64_and_cannot_cross_accounts_or_pop3() {
    let id = account_id(1);
    let gmail_id = GmailMessageId {
        account: id,
        value: 9_007_199_254_740_993,
    };
    assert_eq!(gmail_id.decimal(), "9007199254740993");
    let mut imap = MessageSummary::new(MessageLocator::Imap(ImapLocator {
        mailbox: MailboxId::new(id, "Inbox".into()).unwrap(),
        uid_validity: NonZeroU32::MIN,
        uid: NonZeroU32::MIN,
    }));
    assert_eq!(imap.size_bytes, None);
    assert_eq!(imap.read, None);
    assert_eq!(imap.header_date, None);
    assert_eq!(imap.internal_date, None);
    let metadata = GmailMetadata {
        message_id: gmail_id,
        thread_id: None,
        labels: vec!["Inbox".into()],
    };
    imap.set_gmail(metadata.clone()).unwrap();
    assert_eq!(imap.gmail(), Some(&metadata));
    imap.subject = Some("synthetic-subject".into());
    assert!(!format!("{imap:?}").contains("synthetic-subject"));
    assert!(!format!("{metadata:?}").contains("Inbox"));
    let wrong = GmailMetadata {
        message_id: GmailMessageId {
            account: account_id(2),
            value: gmail_id.value,
        },
        ..metadata.clone()
    };
    assert_eq!(
        imap.set_gmail(wrong),
        Err(CoreError::InvalidIdentity("Gmail message"))
    );
    let mut pop3 = MessageSummary::new(MessageLocator::Pop3(
        Pop3Locator::new(id, NonZeroU64::MIN, NonZeroU32::MIN, None).unwrap(),
    ));
    assert_eq!(
        pop3.set_gmail(metadata),
        Err(CoreError::InvalidIdentity("Gmail message"))
    );
}

#[test]
fn capabilities_are_protocol_specific_and_advertised_is_not_verified() {
    let imap = Capabilities::Imap(ImapCapabilities {
        special_use: Support::Verified,
        gmail_extension: Support::Advertised,
    });
    assert_eq!(
        imap.support(Capability::ImapSpecialUse),
        Ok(Support::Verified)
    );
    assert_eq!(
        imap.require_verified(Capability::GmailExtension),
        Err(CoreError::CapabilityUnavailable("requested feature"))
    );
    assert_eq!(
        imap.support(Capability::Pop3Top),
        Err(CoreError::CapabilityMismatch("requested feature"))
    );
    let pop3 = Capabilities::Pop3(Pop3Capabilities {
        top: Support::Verified,
        ..Default::default()
    });
    assert_eq!(pop3.support(Capability::Pop3Top), Ok(Support::Verified));
    assert_eq!(
        pop3.support(Capability::GmailExtension),
        Err(CoreError::CapabilityMismatch("requested feature"))
    );
    assert_eq!(ProviderKind::GmailImap.protocol(), Protocol::Imap);
}

#[test]
fn every_remote_mutation_is_rejected_by_the_core_policy() {
    let mutations = [
        RemoteMutation::ImapStore,
        RemoteMutation::ImapAppend,
        RemoteMutation::ImapMove,
        RemoteMutation::ImapCopy,
        RemoteMutation::ImapExpunge,
        RemoteMutation::ImapClose,
        RemoteMutation::ImapMailboxManagement,
        RemoteMutation::Pop3Delete,
    ];
    for mutation in mutations {
        assert_eq!(
            ReadOnlyPolicy.authorize(&RemoteOperation::Mutation(mutation)),
            Err(CoreError::ReadOnlyViolation(mutation.name()))
        );
    }
    assert_eq!(
        ReadOnlyPolicy.authorize(&RemoteOperation::Read(ReadOperation::ListMailboxes)),
        Ok(())
    );
}

#[test]
fn session_rejects_mutation_before_adapter_and_tracks_lifecycle() {
    let id = account_id(1);
    let paths = resolve_paths(&context(Platform::Linux), &SessionSettings::default()).unwrap();
    let mut session = Session::new(
        account(id, Protocol::Imap, ProviderKind::GenericImap),
        paths,
    );
    let mut source =
        MockImap::new(id, ImapCapabilities::default(), synthetic_imap(id).unwrap()).unwrap();
    assert_eq!(session.state(), SessionState::Disconnected);
    assert_eq!(
        session.perform(
            &mut source,
            RemoteOperation::Mutation(RemoteMutation::ImapStore)
        ),
        Err(CoreError::ReadOnlyViolation("IMAP STORE"))
    );
    assert!(source.operations().is_empty());
    session.begin(&source).unwrap();
    let result = session
        .perform(
            &mut source,
            RemoteOperation::Read(ReadOperation::ListMailboxes),
        )
        .unwrap();
    assert!(matches!(result, ReadResponse::Mailboxes(items) if items.len() == 1));
    assert_eq!(source.operations().len(), 1);
    assert_eq!(
        session.perform(
            &mut source,
            RemoteOperation::Mutation(RemoteMutation::ImapAppend)
        ),
        Err(CoreError::ReadOnlyViolation("IMAP APPEND"))
    );
    assert_eq!(source.operations().len(), 1);
    session.close().unwrap();
    assert_eq!(session.state(), SessionState::Closed);
    assert_eq!(
        session.perform(
            &mut source,
            RemoteOperation::Read(ReadOperation::ListMailboxes)
        ),
        Err(CoreError::InvalidState("perform a read"))
    );
}

#[test]
fn session_rejects_cross_account_requests_and_adapters() {
    let first = account_id(1);
    let second = account_id(2);
    let paths = resolve_paths(&context(Platform::Linux), &SessionSettings::default()).unwrap();
    let mut session = Session::new(
        account(first, Protocol::Imap, ProviderKind::GenericImap),
        paths,
    );
    let mut wrong = MockImap::new(
        second,
        ImapCapabilities::default(),
        synthetic_imap(second).unwrap(),
    )
    .unwrap();
    assert_eq!(
        session.begin(&wrong),
        Err(CoreError::InvalidAccount("adapter identity"))
    );
    let right = MockImap::new(
        first,
        ImapCapabilities::default(),
        synthetic_imap(first).unwrap(),
    )
    .unwrap();
    session.begin(&right).unwrap();
    assert_eq!(
        session.perform(
            &mut wrong,
            RemoteOperation::Read(ReadOperation::ListMailboxes)
        ),
        Err(CoreError::InvalidAccount("adapter identity"))
    );
    let mailbox = MailboxId::new(second, "Inbox".into()).unwrap();
    let mut right = right;
    assert_eq!(
        session.perform(
            &mut right,
            RemoteOperation::Read(ReadOperation::ListMessages(mailbox))
        ),
        Err(CoreError::InvalidIdentity("request account"))
    );
    assert!(right.operations().is_empty());
}

#[test]
fn session_rejects_wrong_protocol_locator_before_mock_read() {
    let id = account_id(1);
    let paths = resolve_paths(&context(Platform::Linux), &SessionSettings::default()).unwrap();
    let mut session = Session::new(
        account(id, Protocol::Pop3, ProviderKind::GenericPop3),
        paths,
    );
    let mut source = MockPop3::new(
        id,
        Pop3Capabilities {
            top: Support::Verified,
            ..Default::default()
        },
        synthetic_pop3(id).unwrap(),
    )
    .unwrap();
    session.begin(&source).unwrap();
    let imap = MessageLocator::Imap(ImapLocator {
        mailbox: MailboxId::new(id, "Inbox".into()).unwrap(),
        uid_validity: NonZeroU32::MIN,
        uid: NonZeroU32::MIN,
    });
    assert_eq!(
        session.perform(
            &mut source,
            RemoteOperation::Read(ReadOperation::PreviewText(imap))
        ),
        Err(CoreError::InvalidIdentity("request protocol"))
    );
    assert!(source.operations().is_empty());
}

#[test]
fn session_requires_verified_pop3_top_before_adapter_read() {
    let id = account_id(1);
    let paths = resolve_paths(&context(Platform::Linux), &SessionSettings::default()).unwrap();
    let mut session = Session::new(
        account(id, Protocol::Pop3, ProviderKind::GenericPop3),
        paths,
    );
    let fixture = synthetic_pop3(id).unwrap();
    let locator = fixture.messages[0].locator.clone();
    let mut source = MockPop3::new(
        id,
        Pop3Capabilities {
            top: Support::Advertised,
            ..Default::default()
        },
        fixture,
    )
    .unwrap();
    session.begin(&source).unwrap();
    assert_eq!(
        session.perform(
            &mut source,
            RemoteOperation::Read(ReadOperation::PreviewText(locator))
        ),
        Err(CoreError::CapabilityUnavailable("requested feature"))
    );
    assert!(source.operations().is_empty());
}

#[test]
fn mock_imap_and_gmail_are_synthetic_and_account_scoped() {
    let id = account_id(1);
    assert_eq!(
        MockImap::new(
            id,
            ImapCapabilities::default(),
            synthetic_imap(account_id(2)).unwrap()
        )
        .err(),
        Some(CoreError::InvalidIdentity(
            "mock fixture account or protocol"
        ))
    );
    let fixture = synthetic_gmail(id).unwrap();
    assert_eq!(fixture.messages.len(), 3);
    let ids: Vec<_> = fixture
        .messages
        .iter()
        .map(|message| message.gmail().unwrap().message_id)
        .collect();
    assert!(ids.iter().all(|candidate| *candidate == ids[0]));
    assert_eq!(
        fixture
            .messages
            .iter()
            .map(|message| message.size_bytes.unwrap())
            .sum::<u64>(),
        30 * 1024 * 1024
    );
    assert_eq!(ids[0].decimal(), "9007199254740993");
    assert!(
        fixture
            .messages
            .iter()
            .all(|message| message.gmail().unwrap().labels.len() == 3)
    );
    let mut source = MockImap::new(
        id,
        ImapCapabilities {
            gmail_extension: Support::Verified,
            ..Default::default()
        },
        fixture,
    )
    .unwrap();
    let folders = source.read(ReadOperation::ListMailboxes).unwrap();
    assert!(matches!(folders, ReadResponse::Mailboxes(items) if items.len() == 3));
    assert_eq!(source.operations().len(), 1);
}

#[test]
fn gmail_accounting_deduplicates_entries_and_reports_partial_metadata() {
    let id = account_id(1);
    let complete = synthetic_gmail(id).unwrap();
    let summary = gmail_storage(&complete.messages).unwrap();
    assert_eq!(summary.logical_entry_count, 3);
    assert_eq!(summary.logical_bytes, Some(30 * 1024 * 1024));
    assert_eq!(summary.unique_message_count, Some(1));
    assert_eq!(summary.unique_message_bytes, Some(10 * 1024 * 1024));
    assert_eq!(summary.completeness, GmailAccountingCompleteness::Complete);

    let partial = synthetic_gmail_partial(id).unwrap();
    let summary = gmail_storage(&partial.messages).unwrap();
    assert_eq!(summary.missing_identity_count, 1);
    assert_eq!(summary.unique_message_count, None);
    assert_eq!(summary.unique_message_bytes, None);
    assert_eq!(summary.completeness, GmailAccountingCompleteness::Partial);
}

#[test]
fn mock_pop3_top_requires_verified_capability() {
    let id = account_id(1);
    let fixture = synthetic_pop3(id).unwrap();
    let locator = fixture.messages[0].locator.clone();
    let mut advertised = MockPop3::new(
        id,
        Pop3Capabilities {
            top: Support::Advertised,
            ..Default::default()
        },
        fixture.clone(),
    )
    .unwrap();
    assert_eq!(
        advertised.read(ReadOperation::PreviewText(locator.clone())),
        Err(CoreError::CapabilityUnavailable("requested feature"))
    );
    assert!(advertised.operations().is_empty());
    let mut verified = MockPop3::new(
        id,
        Pop3Capabilities {
            top: Support::Verified,
            ..Default::default()
        },
        fixture,
    )
    .unwrap();
    assert!(
        matches!(verified.read(ReadOperation::PreviewText(locator)), Ok(ReadResponse::PreviewText(text)) if text.contains("Synthetic"))
    );
}

#[test]
fn path_precedence_and_each_platform_are_explicit() {
    let linux = context(Platform::Linux);
    let base = path_test_base();
    assert_eq!(
        resolve_paths(&linux, &SessionSettings::default())
            .unwrap()
            .data_root(),
        Some(base.join("xdg").join("data").join("mailscalpel").as_path())
    );
    let mut marker = linux.clone();
    marker.portable_marker_present = true;
    let portable = resolve_paths(&marker, &SessionSettings::default()).unwrap();
    assert_eq!(portable.mode(), SessionMode::Portable);
    assert_eq!(
        portable.data_root(),
        Some(base.join("portable").join("mailscalpel-data").as_path())
    );
    let explicit = SessionSettings {
        data_dir: Some(base.join("chosen").join("data")),
        ..Default::default()
    };
    assert_eq!(
        resolve_paths(&marker, &explicit).unwrap().data_root(),
        Some(base.join("chosen").join("data").as_path())
    );
    assert_eq!(
        resolve_paths(&context(Platform::Windows), &SessionSettings::default())
            .unwrap()
            .data_root(),
        Some(
            base.join("windows")
                .join("local")
                .join("MailScalpel")
                .as_path()
        )
    );
    assert_eq!(
        resolve_paths(&context(Platform::MacOS), &SessionSettings::default())
            .unwrap()
            .data_root(),
        Some(
            base.join("home")
                .join("synthetic")
                .join("Library")
                .join("Application Support")
                .join("MailScalpel")
                .as_path()
        )
    );
    let mut mac_bundle = context(Platform::MacOS);
    mac_bundle.executable = base
        .join("Applications")
        .join("MailScalpel.app")
        .join("Contents")
        .join("MacOS")
        .join("mailscalpel");
    assert_eq!(
        resolve_paths(
            &mac_bundle,
            &SessionSettings {
                portable: true,
                ..Default::default()
            }
        )
        .unwrap()
        .data_root(),
        Some(base.join("Applications").join("mailscalpel-data").as_path())
    );
}

#[test]
fn path_errors_do_not_fall_back_to_unrequested_persistence() {
    let mut linux = context(Platform::Linux);
    let base = path_test_base();
    linux.xdg_data_home = Some(PathBuf::from("relative"));
    assert_eq!(
        resolve_paths(&linux, &SessionSettings::default())
            .unwrap()
            .data_root(),
        Some(
            base.join("home")
                .join("synthetic")
                .join(".local")
                .join("share")
                .join("mailscalpel")
                .as_path()
        )
    );
    linux.home = None;
    assert_eq!(
        resolve_paths(&linux, &SessionSettings::default()),
        Err(CoreError::InvalidPath(
            "no platform application data directory"
        ))
    );
    assert_eq!(
        resolve_paths(
            &context(Platform::Linux),
            &SessionSettings {
                portable: true,
                data_dir: Some(base.join("chosen")),
                ..Default::default()
            }
        ),
        Err(CoreError::InvalidPath(
            "--portable conflicts with --data-dir"
        ))
    );
    assert_eq!(
        resolve_paths(
            &context(Platform::Linux),
            &SessionSettings {
                data_dir: Some(PathBuf::from("relative")),
                ..Default::default()
            }
        ),
        Err(CoreError::InvalidPath("--data-dir must be absolute"))
    );
}

#[test]
fn private_mode_overrides_portable_marker_and_conflicting_path_flags() {
    let mut host = context(Platform::Linux);
    host.portable_marker_present = true;
    let paths = resolve_paths(
        &host,
        &SessionSettings {
            private: true,
            portable: true,
            data_dir: Some(PathBuf::from("relative/path")),
        },
    )
    .unwrap();
    assert_eq!(paths.mode(), SessionMode::Private);
    assert_eq!(paths.data_root(), None);
}

#[test]
fn private_mode_owns_no_data_path_and_close_preserves_exports() {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let directory = std::env::temp_dir().join(format!(
        "mailscalpel-p01-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&directory).unwrap();
    let export = directory.join("explicit-user-export.txt");
    fs::write(&export, b"synthetic export").unwrap();
    let paths = resolve_paths(
        &context(Platform::Linux),
        &SessionSettings {
            private: true,
            data_dir: Some(directory.clone()),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(paths.mode(), SessionMode::Private);
    assert_eq!(paths.data_root(), None);
    let id = account_id(1);
    let mut session = Session::new(
        account(id, Protocol::Imap, ProviderKind::GenericImap),
        paths,
    );
    let source =
        MockImap::new(id, ImapCapabilities::default(), synthetic_imap(id).unwrap()).unwrap();
    session.begin(&source).unwrap();
    session.close().unwrap();
    assert_eq!(fs::read(&export).unwrap(), b"synthetic export");
    assert_eq!(fs::read_dir(&directory).unwrap().count(), 1);
    fs::remove_dir_all(&directory).unwrap();
}

struct SyntheticCredentialSource;

impl CredentialSource for SyntheticCredentialSource {
    fn acquire(&mut self, _account: AccountId) -> Result<Credential, CoreError> {
        Ok(Credential {
            method: AuthMethod::AppPassword,
            secret: Secret::new(b"synthetic-secret".to_vec())?,
        })
    }
}

#[test]
fn credentials_and_structured_errors_are_redacted() {
    let credential = SyntheticCredentialSource.acquire(account_id(1)).unwrap();
    assert_eq!(credential.secret.expose(), b"synthetic-secret");
    assert!(!format!("{credential:?}").contains("synthetic-secret"));
    assert_eq!(
        Secret::new(vec![]).err(),
        Some(CoreError::InvalidAccount("credential"))
    );
    let error = CoreError::Protocol {
        protocol: Protocol::Imap,
        operation: "fetch",
        source: ProtocolError::Timeout,
    };
    assert_eq!(error.to_string(), "Imap fetch failed: Timeout");
    assert_eq!(
        format!(
            "{:?}",
            ReadResponse::PreviewText("synthetic-private-text".into())
        ),
        "PreviewText([redacted])"
    );
}
