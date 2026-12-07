// SPDX-License-Identifier: MPL-2.0
//! A fixed-command, read-only IMAP boundary. Every response has a byte budget.
use std::{
    fmt,
    future::Future,
    io,
    num::NonZeroU32,
    pin::Pin,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    task::{Context, Poll},
    time::Duration,
};

use async_imap::{
    Client, Session as WireSession,
    types::{Fetch, Flag},
};
use futures_util::StreamExt;
use imap_proto::{Capability as WireCapability, Response, SectionPath, Status};
use rustls::{
    ClientConfig, RootCertStore,
    pki_types::{CertificateDer, ServerName},
};
use tokio::{
    io::{AsyncRead, AsyncWrite, AsyncWriteExt, ReadBuf},
    net::TcpStream,
    time::timeout,
};
use tokio_rustls::{TlsConnector, client::TlsStream};
use tokio_util::sync::CancellationToken;

use crate::{
    auth::{AuthMethod, Credential},
    capability::{ImapCapabilities, Support},
    error::{CoreError, ProtocolError},
    model::{
        AccountConfig, AttachmentId, GmailMessageId, GmailMetadata, ImapLocator, MailboxId,
        MessageLocator, MessageSummary, MetadataCompleteness, Protocol,
    },
    policy::{ReadOnlyPolicy, ReadOperation, RemoteOperation},
    provider::ProviderKind,
};

const SMALL_RESPONSE: usize = 2 * 1024 * 1024;
const SEARCH_RESPONSE: usize = 8 * 1024 * 1024;
const CHUNK: usize = 64 * 1024;
const CHUNK_RESPONSE: usize = 128 * 1024;
const HEADER_LIMIT: usize = 64 * 1024;

fn error(operation: &'static str, source: ProtocolError) -> CoreError {
    CoreError::Protocol {
        protocol: Protocol::Imap,
        operation,
        source,
    }
}
fn rejected(operation: &'static str) -> CoreError {
    error(operation, ProtocolError::Rejected)
}
fn malformed(operation: &'static str) -> CoreError {
    error(operation, ProtocolError::MalformedResponse)
}
fn disconnected(operation: &'static str) -> CoreError {
    error(operation, ProtocolError::Disconnected)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TlsMode {
    Implicit,
    StartTls,
}

#[derive(Clone, Copy, Debug)]
pub struct ImapLimits {
    pub connect_timeout: Duration,
    pub command_timeout: Duration,
    pub max_export_bytes: u64,
}
impl Default for ImapLimits {
    fn default() -> Self {
        Self {
            connect_timeout: Duration::from_secs(10),
            command_timeout: Duration::from_secs(30),
            max_export_bytes: 1024 * 1024 * 1024,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ImapFolder {
    pub id: MailboxId,
    pub delimiter: Option<String>,
    pub attributes: Vec<String>,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ExaminedMailbox {
    pub id: MailboxId,
    pub uid_validity: NonZeroU32,
    pub exists: u32,
}

// The transport is private so callers cannot issue arbitrary IMAP commands.
enum Transport {
    Plain(TcpStream),
    Tls(Pin<Box<TlsStream<TcpStream>>>),
}
impl fmt::Debug for Transport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Transport([redacted])")
    }
}
impl AsyncRead for Transport {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Self::Plain(s) => Pin::new(s).poll_read(cx, buf),
            Self::Tls(s) => s.as_mut().poll_read(cx, buf),
        }
    }
}
impl AsyncWrite for Transport {
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        bytes: &[u8],
    ) -> Poll<io::Result<usize>> {
        match self.get_mut() {
            Self::Plain(s) => Pin::new(s).poll_write(cx, bytes),
            Self::Tls(s) => s.as_mut().poll_write(cx, bytes),
        }
    }
    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Self::Plain(s) => Pin::new(s).poll_flush(cx),
            Self::Tls(s) => s.as_mut().poll_flush(cx),
        }
    }
    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Self::Plain(s) => Pin::new(s).poll_shutdown(cx),
            Self::Tls(s) => s.as_mut().poll_shutdown(cx),
        }
    }
}

// The upstream parser may reserve based on an announced literal length before reading it.
// This small framing check rejects oversized announcements before forwarding bytes to it.
#[derive(Default)]
struct LiteralGuard {
    tail: Vec<u8>,
    payload_remaining: usize,
}
impl LiteralGuard {
    fn check(&mut self, bytes: &[u8], allowed_literal: usize) -> io::Result<()> {
        for &byte in bytes {
            if self.payload_remaining != 0 {
                self.payload_remaining -= 1;
                continue;
            }
            self.tail.push(byte);
            if self.tail.len() > 64 {
                self.tail.remove(0);
            }
            if byte != b'\n' {
                continue;
            }
            if self.tail.ends_with(b"}\r\n") {
                let before_close = &self.tail[..self.tail.len() - 3];
                if let Some(open) = before_close.iter().rposition(|&part| part == b'{') {
                    let digits = &before_close[open + 1..];
                    let length = std::str::from_utf8(digits)
                        .ok()
                        .and_then(|n| n.parse::<usize>().ok());
                    match length {
                        Some(length) if length <= allowed_literal => {
                            self.payload_remaining = length
                        }
                        _ => return Err(io::Error::other("IMAP literal limit")),
                    }
                }
            }
            self.tail.clear();
        }
        Ok(())
    }
}

struct BudgetedIo {
    inner: Transport,
    remaining: Arc<AtomicUsize>,
    literal_guard: LiteralGuard,
}
impl fmt::Debug for BudgetedIo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("BudgetedIo([redacted])")
    }
}
impl AsyncRead for BudgetedIo {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        output: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        let allowed = this
            .remaining
            .load(Ordering::Relaxed)
            .min(output.remaining())
            .min(8192);
        if output.remaining() == 0 {
            return Poll::Ready(Ok(()));
        }
        if allowed == 0 {
            return Poll::Ready(Err(io::Error::other("IMAP response limit")));
        }
        let mut scratch = [0u8; 8192];
        let mut limited = ReadBuf::new(&mut scratch[..allowed]);
        match Pin::new(&mut this.inner).poll_read(cx, &mut limited) {
            Poll::Ready(Ok(())) => {
                let read = limited.filled().len();
                if let Err(err) = this
                    .literal_guard
                    .check(&scratch[..read], this.remaining.load(Ordering::Relaxed))
                {
                    return Poll::Ready(Err(err));
                }
                this.remaining.fetch_sub(read, Ordering::Relaxed);
                output.put_slice(&scratch[..read]);
                Poll::Ready(Ok(()))
            }
            other => other,
        }
    }
}
impl AsyncWrite for BudgetedIo {
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        bytes: &[u8],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.get_mut().inner).poll_write(cx, bytes)
    }
    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.get_mut().inner).poll_flush(cx)
    }
    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.get_mut().inner).poll_shutdown(cx)
    }
}

type Connection = WireSession<BudgetedIo>;
type CommandFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, CoreError>> + Send + 'a>>;

#[derive(Default)]
struct PreauthCaps {
    starttls: bool,
    login_disabled: bool,
}
async fn preauth_capabilities(
    client: &mut Client<BudgetedIo>,
    tag: &'static str,
) -> Result<PreauthCaps, CoreError> {
    // Fixed tag avoids colliding with async-imap's A-prefixed command counter.
    client
        .get_mut()
        .write_all(format!("{tag} CAPABILITY\r\n").as_bytes())
        .await
        .map_err(|_| disconnected("CAPABILITY"))?;
    let mut result = PreauthCaps::default();
    let mut seen = false;
    loop {
        let response = client
            .read_response()
            .await
            .map_err(|_| malformed("CAPABILITY"))?
            .ok_or_else(|| disconnected("CAPABILITY"))?;
        match response.parsed() {
            Response::Capabilities(caps) => {
                seen = true;
                result.starttls = caps.iter().any(|cap| matches!(cap, WireCapability::Atom(name) if name.eq_ignore_ascii_case("STARTTLS")));
                result.login_disabled = caps.iter().any(|cap| matches!(cap, WireCapability::Atom(name) if name.eq_ignore_ascii_case("LOGINDISABLED")));
            }
            Response::Done {
                tag: received,
                status,
                ..
            } if received.0 == tag => {
                return if *status == Status::Ok && seen {
                    Ok(result)
                } else {
                    Err(malformed("CAPABILITY"))
                };
            }
            Response::Data {
                status: Status::Bye,
                ..
            } => return Err(disconnected("CAPABILITY")),
            _ => {}
        }
    }
}

pub struct ImapEngine {
    account: AccountConfig,
    session: Option<Connection>,
    selected: Option<ExaminedMailbox>,
    capabilities: ImapCapabilities,
    limits: ImapLimits,
    budget: Arc<AtomicUsize>,
    policy: ReadOnlyPolicy,
}

impl ImapEngine {
    /// Additional CA roots are intended for local synthetic servers; normal calls use OS roots.
    pub async fn connect(
        account: AccountConfig,
        credential: Credential,
        tls_mode: TlsMode,
        limits: ImapLimits,
        cancel: &CancellationToken,
        extra_roots: &[CertificateDer<'static>],
    ) -> Result<Self, CoreError> {
        if account.protocol() != Protocol::Imap {
            return Err(CoreError::InvalidAccount("IMAP protocol"));
        }
        if credential.method != account.auth_method() {
            return Err(CoreError::InvalidAccount("authentication method"));
        }
        if credential.method == AuthMethod::OAuth2 {
            return Err(CoreError::CapabilityUnavailable("OAuth2 login"));
        }
        let host = account.host().to_owned();
        let port = account.port();
        let username = account.username().to_owned();
        let password = std::str::from_utf8(credential.secret.expose())
            .map_err(|_| CoreError::InvalidAccount("credential encoding"))?;
        let mut roots = RootCertStore::empty();
        let native = rustls_native_certs::load_native_certs();
        for cert in native.certs {
            let _ = roots.add(cert);
        }
        for cert in extra_roots {
            roots
                .add(cert.clone())
                .map_err(|_| error("TLS", ProtocolError::TlsValidationFailed))?;
        }
        if roots.is_empty() {
            return Err(error("TLS", ProtocolError::TlsValidationFailed));
        }
        let tls = TlsConnector::from(Arc::new(
            ClientConfig::builder()
                .with_root_certificates(roots)
                .with_no_client_auth(),
        ));
        let domain = ServerName::try_from(host.clone())
            .map_err(|_| CoreError::InvalidAccount("TLS server name"))?;
        let budget = Arc::new(AtomicUsize::new(SMALL_RESPONSE));
        let connect = async {
            let tcp = TcpStream::connect((host.as_str(), port))
                .await
                .map_err(|_| disconnected("connect"))?;
            let stream = match tls_mode {
                TlsMode::Implicit => Transport::Tls(Box::pin(
                    tls.connect(domain.clone(), tcp)
                        .await
                        .map_err(|_| error("TLS", ProtocolError::TlsValidationFailed))?,
                )),
                TlsMode::StartTls => Transport::Plain(tcp),
            };
            let mut client = Client::new(BudgetedIo {
                inner: stream,
                remaining: budget.clone(),
                literal_guard: LiteralGuard::default(),
            });
            client
                .read_response()
                .await
                .map_err(|_| malformed("greeting"))?
                .ok_or_else(|| disconnected("greeting"))?;
            if tls_mode == TlsMode::StartTls {
                budget.store(SMALL_RESPONSE, Ordering::Relaxed);
                let capabilities = preauth_capabilities(&mut client, "M0").await?;
                if !capabilities.starttls {
                    return Err(rejected("STARTTLS unavailable"));
                }
                budget.store(SMALL_RESPONSE, Ordering::Relaxed);
                client
                    .run_command_and_check_ok("STARTTLS", None)
                    .await
                    .map_err(|_| rejected("STARTTLS"))?;
                let mut wire = client.into_inner();
                let tcp = match wire.inner {
                    Transport::Plain(tcp) => tcp,
                    Transport::Tls(_) => return Err(malformed("STARTTLS transport")),
                };
                wire.inner = Transport::Tls(Box::pin(
                    tls.connect(domain, tcp)
                        .await
                        .map_err(|_| error("TLS", ProtocolError::TlsValidationFailed))?,
                ));
                client = Client::new(wire);
            }
            budget.store(SMALL_RESPONSE, Ordering::Relaxed);
            let caps = preauth_capabilities(&mut client, "M1").await?;
            if caps.login_disabled {
                return Err(rejected("LOGIN disabled"));
            }
            // LOGIN is issued only after verified TLS. The library validates CR/LF input.
            budget.store(SMALL_RESPONSE, Ordering::Relaxed);
            let mut session = client
                .login(username, password)
                .await
                .map_err(|_| error("LOGIN", ProtocolError::AuthenticationRejected))?;
            budget.store(SMALL_RESPONSE, Ordering::Relaxed);
            let caps = session
                .capabilities()
                .await
                .map_err(|_| malformed("CAPABILITY"))?;
            let capabilities = ImapCapabilities {
                special_use: if caps.has_str("SPECIAL-USE") {
                    Support::Advertised
                } else {
                    Support::Unsupported
                },
                gmail_extension: if caps.has_str("X-GM-EXT-1") {
                    Support::Advertised
                } else {
                    Support::Unsupported
                },
            };
            Ok((session, capabilities))
        };
        let (session, capabilities) = tokio::select! {
            _ = cancel.cancelled() => return Err(error("connect", ProtocolError::Disconnected)),
            result = timeout(limits.connect_timeout, connect) => result.map_err(|_| error("connect", ProtocolError::Timeout))??,
        };
        Ok(Self {
            account,
            session: Some(session),
            selected: None,
            capabilities,
            limits,
            budget,
            policy: ReadOnlyPolicy,
        })
    }

    pub const fn capabilities(&self) -> ImapCapabilities {
        self.capabilities
    }
    pub fn selected(&self) -> Option<&ExaminedMailbox> {
        self.selected.as_ref()
    }
    pub fn authorize(&self, operation: &RemoteOperation) -> Result<(), CoreError> {
        self.policy.authorize(operation)
    }

    async fn run<T>(
        &mut self,
        operation: &'static str,
        max_response: usize,
        cancel: &CancellationToken,
        command: impl for<'a> FnOnce(&'a mut Connection) -> CommandFuture<'a, T>,
    ) -> Result<T, CoreError> {
        let mut session = self.session.take().ok_or_else(|| disconnected(operation))?;
        self.budget.store(max_response, Ordering::Relaxed);
        let result = tokio::select! {
            _ = cancel.cancelled() => Err(error(operation, ProtocolError::Disconnected)),
            outcome = timeout(self.limits.command_timeout, command(&mut session)) => outcome.map_err(|_| error(operation, ProtocolError::Timeout))?,
        };
        if result.is_ok() {
            self.session = Some(session);
        } else {
            self.selected = None;
        }
        result
    }

    pub async fn list_folders(
        &mut self,
        cancel: &CancellationToken,
    ) -> Result<Vec<ImapFolder>, CoreError> {
        self.authorize(&RemoteOperation::Read(ReadOperation::ListMailboxes))?;
        let account = self.account.id();
        self.run("LIST", SMALL_RESPONSE, cancel, move |session| {
            Box::pin(async move {
                let mut stream = session
                    .list(None, Some("\"*\""))
                    .await
                    .map_err(|_| rejected("LIST"))?;
                let mut result = Vec::new();
                while let Some(item) = stream.next().await {
                    let item = item.map_err(|_| malformed("LIST"))?;
                    if result.len() >= 4096 {
                        return Err(malformed("LIST count"));
                    }
                    result.push(ImapFolder {
                        id: MailboxId::new(account, item.name().to_owned())?,
                        delimiter: item.delimiter().map(str::to_owned),
                        attributes: item.attributes().iter().map(|a| format!("{a:?}")).collect(),
                    });
                }
                Ok(result)
            })
        })
        .await
    }

    pub async fn examine(
        &mut self,
        mailbox: MailboxId,
        cancel: &CancellationToken,
    ) -> Result<ExaminedMailbox, CoreError> {
        if mailbox.account() != self.account.id() {
            return Err(CoreError::InvalidIdentity("mailbox account"));
        }
        self.authorize(&RemoteOperation::Read(ReadOperation::ListMessages(
            mailbox.clone(),
        )))?;
        let old = self.selected.take();
        let name = mailbox.name().to_owned();
        let examined = self
            .run("EXAMINE", SMALL_RESPONSE, cancel, move |session| {
                Box::pin(async move {
                    let result = session
                        .examine(name)
                        .await
                        .map_err(|_| rejected("EXAMINE"))?;
                    let validity = result
                        .uid_validity
                        .and_then(NonZeroU32::new)
                        .ok_or_else(|| malformed("UIDVALIDITY"))?;
                    Ok(ExaminedMailbox {
                        id: mailbox,
                        uid_validity: validity,
                        exists: result.exists,
                    })
                })
            })
            .await?;
        if old
            .as_ref()
            .is_some_and(|old| old.id == examined.id && old.uid_validity != examined.uid_validity)
        {
            self.session = None;
            return Err(CoreError::InvalidIdentity("UIDVALIDITY changed"));
        }
        self.selected = Some(examined.clone());
        Ok(examined)
    }

    fn checked_locator(&self, locator: &ImapLocator) -> Result<(), CoreError> {
        let selected = self
            .selected
            .as_ref()
            .ok_or(CoreError::InvalidState("read before EXAMINE"))?;
        if locator.mailbox != selected.id || locator.uid_validity != selected.uid_validity {
            return Err(CoreError::InvalidIdentity("stale IMAP locator"));
        }
        Ok(())
    }

    pub async fn list_metadata(
        &mut self,
        first: usize,
        count: usize,
        cancel: &CancellationToken,
    ) -> Result<Vec<MessageSummary>, CoreError> {
        let selected = self
            .selected
            .clone()
            .ok_or(CoreError::InvalidState("list before EXAMINE"))?;
        if count == 0 || count > 100 {
            return Err(CoreError::InvalidState("request 1..100 metadata rows"));
        }
        self.authorize(&RemoteOperation::Read(ReadOperation::ListMessages(
            selected.id.clone(),
        )))?;
        let mut uids: Vec<u32> = self
            .run("UID SEARCH", SEARCH_RESPONSE, cancel, |session| {
                Box::pin(async move {
                    Ok(session
                        .uid_search("ALL")
                        .await
                        .map_err(|_| malformed("UID SEARCH"))?
                        .into_iter()
                        .filter(|uid| *uid != 0)
                        .collect())
                })
            })
            .await?;
        uids.sort_unstable();
        let selected_uids = uids
            .into_iter()
            .skip(first)
            .take(count)
            .map(|uid| uid.to_string())
            .collect::<Vec<_>>();
        if selected_uids.is_empty() {
            return Ok(Vec::new());
        }
        let uid_set = selected_uids.join(",");
        let gmail_enabled = self.account.provider() == ProviderKind::GmailImap
            && matches!(
                self.capabilities.gmail_extension,
                Support::Advertised | Support::Verified
            );
        let account = self.account.id();
        let gmail_fetch = if gmail_enabled {
            " X-GM-MSGID X-GM-LABELS X-GM-THRID"
        } else {
            ""
        };
        self.run(
            "UID FETCH metadata",
            SMALL_RESPONSE,
            cancel,
            move |session| {
                Box::pin(async move {
                    let item_spec = format!(
                        "(UID RFC822.SIZE FLAGS INTERNALDATE ENVELOPE{})",
                        gmail_fetch
                    );
                    let mut stream = session
                        .uid_fetch(uid_set, item_spec.as_str())
                        .await
                        .map_err(|_| rejected("UID FETCH metadata"))?;
                    let mut rows = Vec::new();
                    while let Some(item) = stream.next().await {
                        let fetch = item.map_err(|_| malformed("UID FETCH metadata"))?;
                        if rows.len() >= count {
                            return Err(malformed("UID FETCH count"));
                        }
                        rows.push(summary_from_fetch(
                            &selected,
                            &fetch,
                            gmail_enabled.then_some(account),
                        )?);
                    }
                    rows.sort_by_key(|row| match &row.locator {
                        MessageLocator::Imap(loc) => loc.uid.get(),
                        _ => 0,
                    });
                    Ok(rows)
                })
            },
        )
        .await
        .inspect(|rows| {
            if gmail_enabled
                && self.capabilities.gmail_extension == Support::Advertised
                && rows.iter().any(|row| row.gmail().is_some())
            {
                self.capabilities.gmail_extension = Support::Verified;
            }
        })
    }

    pub async fn headers(
        &mut self,
        locator: &ImapLocator,
        cancel: &CancellationToken,
    ) -> Result<Vec<u8>, CoreError> {
        self.checked_locator(locator)?;
        self.authorize(&RemoteOperation::Read(ReadOperation::PreviewText(
            MessageLocator::Imap(locator.clone()),
        )))?;
        let uid = locator.uid.to_string();
        self.run(
            "UID FETCH headers",
            CHUNK_RESPONSE,
            cancel,
            move |session| {
                Box::pin(async move {
                    let mut stream = session
                        .uid_fetch(uid, "(UID BODY.PEEK[HEADER])")
                        .await
                        .map_err(|_| rejected("UID FETCH headers"))?;
                    let mut result = None;
                    while let Some(item) = stream.next().await {
                        let fetch = item.map_err(|_| malformed("UID FETCH headers"))?;
                        if fetch.uid.is_none() {
                            return Err(malformed("UID FETCH headers"));
                        }
                        if let Some(bytes) = fetch.header() {
                            if bytes.len() > HEADER_LIMIT || result.is_some() {
                                return Err(malformed("header size"));
                            }
                            result = Some(bytes.to_vec());
                        }
                    }
                    result.ok_or_else(|| malformed("missing headers"))
                })
            },
        )
        .await
    }

    pub async fn bodystructure(
        &mut self,
        locator: &ImapLocator,
        cancel: &CancellationToken,
    ) -> Result<String, CoreError> {
        self.checked_locator(locator)?;
        self.authorize(&RemoteOperation::Read(ReadOperation::PreviewText(
            MessageLocator::Imap(locator.clone()),
        )))?;
        let uid = locator.uid.to_string();
        self.run(
            "UID FETCH BODYSTRUCTURE",
            CHUNK_RESPONSE,
            cancel,
            move |session| {
                Box::pin(async move {
                    let mut stream = session
                        .uid_fetch(uid, "(UID BODYSTRUCTURE)")
                        .await
                        .map_err(|_| rejected("UID FETCH BODYSTRUCTURE"))?;
                    let mut result = None;
                    while let Some(item) = stream.next().await {
                        let fetch = item.map_err(|_| malformed("UID FETCH BODYSTRUCTURE"))?;
                        if let Some(structure) = fetch.bodystructure() {
                            let text = format!("{structure:?}");
                            if text.len() > HEADER_LIMIT || result.is_some() {
                                return Err(malformed("BODYSTRUCTURE size"));
                            }
                            result = Some(text);
                        }
                    }
                    result.ok_or_else(|| malformed("missing BODYSTRUCTURE"))
                })
            },
        )
        .await
    }

    pub async fn preview_text(
        &mut self,
        locator: &ImapLocator,
        cancel: &CancellationToken,
    ) -> Result<String, CoreError> {
        self.checked_locator(locator)?;
        self.authorize(&RemoteOperation::Read(ReadOperation::PreviewText(
            MessageLocator::Imap(locator.clone()),
        )))?;
        let uid = locator.uid.to_string();
        self.run(
            "UID FETCH preview",
            CHUNK_RESPONSE,
            cancel,
            move |session| {
                Box::pin(async move {
                    let mut stream = session
                        .uid_fetch(uid, "(UID BODY.PEEK[TEXT]<0.65536>)")
                        .await
                        .map_err(|_| rejected("UID FETCH preview"))?;
                    let mut result = None;
                    while let Some(item) = stream.next().await {
                        let fetch = item.map_err(|_| malformed("UID FETCH preview"))?;
                        if let Some(bytes) = fetch.text() {
                            if bytes.len() > CHUNK || result.is_some() {
                                return Err(malformed("preview size"));
                            }
                            result = Some(
                                String::from_utf8_lossy(bytes)
                                    .chars()
                                    .filter(|c| {
                                        !c.is_control() || *c == '\n' || *c == '\r' || *c == '\t'
                                    })
                                    .collect(),
                            );
                        }
                    }
                    result.ok_or_else(|| malformed("missing preview"))
                })
            },
        )
        .await
    }

    /// Transfers raw EML in fixed-size partial requests. The caller owns the destination.
    pub async fn stream_message<W: AsyncWrite + Unpin>(
        &mut self,
        locator: &ImapLocator,
        destination: &mut W,
        cancel: &CancellationToken,
    ) -> Result<u64, CoreError> {
        self.stream_section(locator, None, destination, cancel)
            .await
    }

    /// Streams the transfer-encoded bytes of one MIME part. Decoding belongs to a later MIME layer.
    pub async fn stream_encoded_part<W: AsyncWrite + Unpin>(
        &mut self,
        attachment: &AttachmentId,
        destination: &mut W,
        cancel: &CancellationToken,
    ) -> Result<u64, CoreError> {
        let MessageLocator::Imap(locator) = attachment.message() else {
            return Err(CoreError::InvalidIdentity("IMAP attachment"));
        };
        let path = attachment
            .part_path()
            .iter()
            .map(|part| part.get())
            .collect();
        self.stream_section(locator, Some(path), destination, cancel)
            .await
    }

    async fn stream_section<W: AsyncWrite + Unpin>(
        &mut self,
        locator: &ImapLocator,
        part: Option<Vec<u32>>,
        destination: &mut W,
        cancel: &CancellationToken,
    ) -> Result<u64, CoreError> {
        self.checked_locator(locator)?;
        self.authorize(&RemoteOperation::Read(ReadOperation::PreviewText(
            MessageLocator::Imap(locator.clone()),
        )))?;
        let uid = locator.uid.get();
        let section_name = part
            .as_ref()
            .map(|parts| {
                parts
                    .iter()
                    .map(u32::to_string)
                    .collect::<Vec<_>>()
                    .join(".")
            })
            .unwrap_or_default();
        let mut offset = 0u64;
        loop {
            if offset > self.limits.max_export_bytes {
                return Err(malformed("export limit"));
            }
            let query = format!("(UID BODY.PEEK[{section_name}]<{offset}.{CHUNK}>)");
            let part_path = part.clone();
            let bytes = self
                .run(
                    "UID FETCH raw chunk",
                    CHUNK_RESPONSE,
                    cancel,
                    move |session| {
                        Box::pin(async move {
                            let mut stream = session
                                .uid_fetch(uid.to_string(), query)
                                .await
                                .map_err(|_| rejected("UID FETCH raw chunk"))?;
                            let mut result = None;
                            while let Some(item) = stream.next().await {
                                let fetch = item.map_err(|_| malformed("UID FETCH raw chunk"))?;
                                if fetch.uid != Some(uid) {
                                    return Err(malformed("UID FETCH raw chunk"));
                                }
                                let body = match &part_path {
                                    Some(path) => {
                                        fetch.section(&SectionPath::Part(path.clone(), None))
                                    }
                                    None => fetch.body(),
                                };
                                if let Some(body) = body {
                                    if body.len() > CHUNK || result.is_some() {
                                        return Err(malformed("raw chunk size"));
                                    }
                                    result = Some(body.to_vec());
                                }
                            }
                            result.ok_or_else(|| malformed("missing raw chunk"))
                        })
                    },
                )
                .await?;
            if bytes.is_empty() {
                break;
            }
            if offset + bytes.len() as u64 > self.limits.max_export_bytes {
                return Err(malformed("export limit"));
            }
            tokio::select! {
                _ = cancel.cancelled() => { self.session = None; return Err(disconnected("export")); }
                write = timeout(self.limits.command_timeout, destination.write_all(&bytes)) => {
                    write.map_err(|_| error("export", ProtocolError::Timeout))?.map_err(|_| error("export", ProtocolError::Rejected))?;
                }
            }
            offset += bytes.len() as u64;
        }
        Ok(offset)
    }

    pub async fn disconnect(mut self) -> Result<(), CoreError> {
        if let Some(mut session) = self.session.take() {
            self.budget.store(SMALL_RESPONSE, Ordering::Relaxed);
            timeout(self.limits.command_timeout, session.logout())
                .await
                .map_err(|_| error("LOGOUT", ProtocolError::Timeout))?
                .map_err(|_| rejected("LOGOUT"))?;
        }
        Ok(())
    }
}

fn safe_header_value(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes)
        .chars()
        .filter(|c| !c.is_control())
        .take(4096)
        .collect()
}
fn summary_from_fetch(
    selected: &ExaminedMailbox,
    fetch: &Fetch,
    gmail_account: Option<crate::model::AccountId>,
) -> Result<MessageSummary, CoreError> {
    let uid = fetch
        .uid
        .and_then(NonZeroU32::new)
        .ok_or_else(|| malformed("missing UID"))?;
    let mut summary = MessageSummary::new(MessageLocator::Imap(ImapLocator {
        mailbox: selected.id.clone(),
        uid_validity: selected.uid_validity,
        uid,
    }));
    summary.size_bytes = fetch.size.map(u64::from);
    summary.read = Some(fetch.flags().any(|flag| flag == Flag::Seen));
    summary.internal_date = fetch.internal_date().map(|date| date.to_rfc3339());
    if let Some(envelope) = fetch.envelope() {
        summary.subject = envelope.subject.as_deref().map(safe_header_value);
        summary.header_date = envelope.date.as_deref().map(safe_header_value);
        summary.from = envelope
            .from
            .as_ref()
            .and_then(|list| list.first())
            .and_then(|address| address.mailbox.as_deref())
            .map(safe_header_value);
        summary.completeness = MetadataCompleteness::Headers;
    }
    if let Some(account) = gmail_account
        && let Some(message_id) = fetch.gmail_msg_id().copied()
    {
        let labels = fetch
            .gmail_labels()
            .map(|labels| {
                labels
                    .iter()
                    .map(|label| label.as_ref().to_owned())
                    .collect()
            })
            .unwrap_or_default();
        summary.set_gmail(GmailMetadata {
            message_id: GmailMessageId {
                account,
                value: message_id,
            },
            thread_id: None,
            labels,
        })?;
    }
    Ok(summary)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{auth::Secret, provider::ProviderKind};
    use rcgen::generate_simple_self_signed;
    use rustls::{
        ServerConfig,
        pki_types::{PrivateKeyDer, PrivatePkcs8KeyDer},
    };
    use tokio::{
        io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
        net::TcpListener,
    };
    use tokio_rustls::TlsAcceptor;

    #[test]
    fn literal_guard_rejects_oversized_announcement_before_parser() {
        let mut guard = LiteralGuard::default();
        guard.check(b"* 1 FETCH (BODY[] {", 128 * 1024).unwrap();
        assert!(guard.check(b"999999999}\r\n", 128 * 1024).is_err());
        let mut guard = LiteralGuard::default();
        guard
            .check(b"* 1 FETCH (BODY[] {3}\r\na{\n)\r\n", 128 * 1024)
            .unwrap();
    }

    #[derive(Clone, Copy)]
    enum Behaviour {
        Normal,
        RejectLogin,
        Malformed,
        Disconnect,
        Stall,
        NoStartTls,
        ChangedValidity,
    }

    struct Fixture {
        port: u16,
        root: CertificateDer<'static>,
        commands: tokio::sync::oneshot::Receiver<Vec<String>>,
    }

    async fn spawn_fixture(behaviour: Behaviour, starttls: bool) -> Fixture {
        let key = generate_simple_self_signed(vec!["localhost".into()]).unwrap();
        let root = key.cert.der().clone();
        let private =
            PrivateKeyDer::from(PrivatePkcs8KeyDer::from(key.signing_key.serialize_der()));
        let server = ServerConfig::builder()
            .with_no_client_auth()
            .with_single_cert(vec![root.clone()], private)
            .unwrap();
        let acceptor = TlsAcceptor::from(Arc::new(server));
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let (sender, commands) = tokio::sync::oneshot::channel();
        tokio::spawn(async move {
            let mut recorded = Vec::new();
            let Ok((stream, _)) = listener.accept().await else {
                return;
            };
            if starttls {
                let mut reader = BufReader::new(stream);
                if reader
                    .get_mut()
                    .write_all(b"* OK synthetic server\r\n")
                    .await
                    .is_err()
                {
                    return;
                }
                loop {
                    let mut line = String::new();
                    if reader.read_line(&mut line).await.unwrap_or(0) == 0 {
                        break;
                    }
                    let (tag, command) = line.trim_end().split_once(' ').unwrap();
                    let verb = command.split_whitespace().next().unwrap_or("");
                    recorded.push(verb.to_string());
                    if verb == "CAPABILITY" {
                        let extensions = if matches!(behaviour, Behaviour::NoStartTls) {
                            "IMAP4rev1"
                        } else {
                            "IMAP4rev1 STARTTLS"
                        };
                        let _ = reader
                            .get_mut()
                            .write_all(
                                format!("* CAPABILITY {extensions}\r\n{tag} OK capability\r\n")
                                    .as_bytes(),
                            )
                            .await;
                    } else if verb == "STARTTLS" {
                        let _ = reader
                            .get_mut()
                            .write_all(format!("{tag} OK begin TLS\r\n").as_bytes())
                            .await;
                        break;
                    } else {
                        break;
                    }
                }
                let stream = reader.into_inner();
                if let Ok(tls) = acceptor.accept(stream).await {
                    serve(tls, behaviour, &mut recorded).await;
                }
            } else if let Ok(mut tls) = acceptor.accept(stream).await
                && tls.write_all(b"* OK synthetic server\r\n").await.is_ok()
            {
                serve(tls, behaviour, &mut recorded).await;
            }
            let _ = sender.send(recorded);
        });
        Fixture {
            port,
            root,
            commands,
        }
    }

    async fn serve<S: AsyncRead + AsyncWrite + Unpin>(
        stream: S,
        behaviour: Behaviour,
        recorded: &mut Vec<String>,
    ) {
        let mut reader = BufReader::new(stream);
        let mut examinations = 0;
        loop {
            let mut line = String::new();
            if reader.read_line(&mut line).await.unwrap_or(0) == 0 {
                break;
            }
            let Some((tag, command)) = line.trim_end().split_once(' ') else {
                break;
            };
            let verb = command.split_whitespace().next().unwrap_or("");
            recorded.push(match verb {
                "UID" => command.to_string(),
                _ => verb.to_string(),
            });
            let reply = match verb {
                "CAPABILITY" => format!(
                    "* CAPABILITY IMAP4rev1 SPECIAL-USE X-GM-EXT-1\r\n{tag} OK capability\r\n"
                ),
                "LOGIN" if matches!(behaviour, Behaviour::RejectLogin) => {
                    format!("{tag} NO secret-would-leak-if-printed\r\n")
                }
                "LOGIN" => format!("{tag} OK authenticated\r\n"),
                "LIST" if matches!(behaviour, Behaviour::Malformed) => {
                    format!("* LIST (broken\r\n{tag} OK list\r\n")
                }
                "LIST" if matches!(behaviour, Behaviour::Disconnect) => break,
                "LIST" if matches!(behaviour, Behaviour::Stall) => {
                    tokio::time::sleep(Duration::from_secs(3)).await;
                    break;
                }
                "LIST" => {
                    format!("* LIST (\\HasNoChildren \\Inbox) \"/\" \"INBOX\"\r\n{tag} OK list\r\n")
                }
                "EXAMINE" => {
                    examinations += 1;
                    let validity =
                        if matches!(behaviour, Behaviour::ChangedValidity) && examinations > 1 {
                            78
                        } else {
                            77
                        };
                    format!(
                        "* FLAGS (\\Seen)\r\n* 1 EXISTS\r\n* OK [UIDVALIDITY {validity}] valid\r\n{tag} OK [READ-ONLY] examined\r\n"
                    )
                }
                "UID" if command.starts_with("UID SEARCH") => {
                    format!("* SEARCH 42\r\n{tag} OK search\r\n")
                }
                "UID" if command.contains("ENVELOPE") => {
                    let gmail_attrs = if command.contains("X-GM-MSGID") {
                        Some(
                            " X-GM-MSGID 9007199254740993 X-GM-LABELS (\\Inbox \\Important \"日本語\") X-GM-THRID 9007199254740993)",
                        )
                    } else {
                        None
                    };
                    if let Some(gmail_attrs) = gmail_attrs {
                        format!(
                            "* 1 FETCH (UID 42 RFC822.SIZE 123 FLAGS (){gmail_attrs}\r\n{tag} OK fetch\r\n"
                        )
                    } else {
                        format!(
                            "* 1 FETCH (UID 42 RFC822.SIZE 123 FLAGS () INTERNALDATE \"01-Jan-2020 00:00:00 +0000\" ENVELOPE (\"Wed, 1 Jan 2020\" \"synthetic\" ((NIL NIL \"sender\" \"example.test\")) NIL NIL NIL NIL NIL NIL NIL))\r\n{tag} OK fetch\r\n"
                        )
                    }
                }
                "UID" if command.contains("BODY.PEEK[HEADER]") => {
                    let body = b"Subject: synthetic\r\n\r\n";
                    format!(
                        "* 1 FETCH (UID 42 BODY[HEADER] {{{}}}\r\n{} )\r\n{tag} OK fetch\r\n",
                        body.len(),
                        String::from_utf8_lossy(body)
                    )
                }
                "UID" if command.contains("BODYSTRUCTURE") => format!(
                    "* 1 FETCH (UID 42 BODYSTRUCTURE (\"TEXT\" \"PLAIN\" NIL NIL NIL \"7BIT\" 5 1))\r\n{tag} OK fetch\r\n"
                ),
                "UID" if command.contains("BODY.PEEK[TEXT]") => {
                    format!("* 1 FETCH (UID 42 BODY[TEXT]<0> {{5}}\r\nhello)\r\n{tag} OK fetch\r\n")
                }
                "UID" if command.contains("BODY.PEEK[1]") => {
                    let offset = command
                        .split('<')
                        .nth(1)
                        .and_then(|s| s.split('.').next())
                        .and_then(|s| s.parse::<usize>().ok())
                        .unwrap_or(0);
                    let bytes = b"encoded-data";
                    let part = bytes.get(offset..).unwrap_or_default();
                    format!(
                        "* 1 FETCH (UID 42 BODY[1]<{offset}> {{{}}}\r\n{})\r\n{tag} OK fetch\r\n",
                        part.len(),
                        String::from_utf8_lossy(part)
                    )
                }
                "UID" if command.contains("BODY.PEEK[]") => {
                    let offset = command
                        .split('<')
                        .nth(1)
                        .and_then(|s| s.split('.').next())
                        .and_then(|s| s.parse::<usize>().ok())
                        .unwrap_or(0);
                    let total: usize = 50 * 1024 * 1024 + 5;
                    let size = total.saturating_sub(offset).min(CHUNK);
                    let header = format!("* 1 FETCH (UID 42 BODY[]<{offset}> {{{size}}}\r\n");
                    if reader.get_mut().write_all(header.as_bytes()).await.is_err() {
                        break;
                    }
                    let block = [b'x'; CHUNK];
                    if reader.get_mut().write_all(&block[..size]).await.is_err() {
                        break;
                    }
                    format!(")\r\n{tag} OK fetch\r\n")
                }
                "LOGOUT" => format!("* BYE done\r\n{tag} OK logout\r\n"),
                _ => format!("{tag} BAD unsupported\r\n"),
            };
            if reader.get_mut().write_all(reply.as_bytes()).await.is_err() {
                break;
            }
            if verb == "LOGOUT" {
                break;
            }
        }
    }

    fn account(port: u16) -> AccountConfig {
        AccountConfig::new(
            crate::model::AccountId::new(1).unwrap(),
            Protocol::Imap,
            ProviderKind::GenericImap,
            "localhost".into(),
            port,
            "synthetic".into(),
            "fixture".into(),
            AuthMethod::Password,
        )
        .unwrap()
    }
    fn gmail_account(port: u16) -> AccountConfig {
        AccountConfig::new(
            crate::model::AccountId::new(1).unwrap(),
            Protocol::Imap,
            ProviderKind::GmailImap,
            "localhost".into(),
            port,
            "synthetic".into(),
            "fixture".into(),
            AuthMethod::Password,
        )
        .unwrap()
    }
    fn credential() -> Credential {
        Credential {
            method: AuthMethod::Password,
            secret: Secret::new(b"synthetic-secret".to_vec()).unwrap(),
        }
    }
    async fn open(fixture: &Fixture, starttls: bool) -> ImapEngine {
        ImapEngine::connect(
            account(fixture.port),
            credential(),
            if starttls {
                TlsMode::StartTls
            } else {
                TlsMode::Implicit
            },
            ImapLimits::default(),
            &CancellationToken::new(),
            std::slice::from_ref(&fixture.root),
        )
        .await
        .unwrap()
    }
    async fn examined(engine: &mut ImapEngine) -> ImapLocator {
        let selected = engine
            .examine(
                MailboxId::new(engine.account.id(), "INBOX".into()).unwrap(),
                &CancellationToken::new(),
            )
            .await
            .unwrap();
        ImapLocator {
            mailbox: selected.id,
            uid_validity: selected.uid_validity,
            uid: NonZeroU32::new(42).unwrap(),
        }
    }

    #[tokio::test]
    async fn tls_read_operations_are_uid_based_and_nonmutating() {
        let fixture = spawn_fixture(Behaviour::Normal, false).await;
        let mut engine = open(&fixture, false).await;
        assert_eq!(engine.capabilities().special_use, Support::Advertised);
        let folders = engine
            .list_folders(&CancellationToken::new())
            .await
            .unwrap();
        assert_eq!(folders[0].id.name(), "INBOX");
        let locator = examined(&mut engine).await;
        let rows = engine
            .list_metadata(0, 10, &CancellationToken::new())
            .await
            .unwrap();
        assert_eq!(rows[0].size_bytes, Some(123));
        assert_eq!(rows[0].read, Some(false));
        assert_eq!(rows[0].subject.as_deref(), Some("synthetic"));
        assert!(
            engine
                .headers(&locator, &CancellationToken::new())
                .await
                .unwrap()
                .starts_with(b"Subject:")
        );
        assert!(
            engine
                .bodystructure(&locator, &CancellationToken::new())
                .await
                .unwrap()
                .contains("Text")
        );
        assert_eq!(
            engine
                .preview_text(&locator, &CancellationToken::new())
                .await
                .unwrap(),
            "hello"
        );
        engine.disconnect().await.unwrap();
        let commands = fixture.commands.await.unwrap();
        assert!(commands.contains(&"EXAMINE".into()));
        assert!(commands.iter().any(|s| s.starts_with("UID FETCH")));
        assert!(commands.iter().any(|s| s.contains("BODY.PEEK[HEADER]")));
        assert!(commands.iter().any(|s| s.contains("BODY.PEEK[TEXT]")));
        assert!(
            commands
                .iter()
                .filter(|s| s.starts_with("UID FETCH"))
                .all(|s| !s.contains(" BODY["))
        );
        assert!(!commands.iter().any(|s| matches!(
            s.as_str(),
            "SELECT" | "STORE" | "DELETE" | "EXPUNGE" | "APPEND" | "MOVE" | "COPY"
        )));
    }

    #[tokio::test]
    async fn starttls_and_certificate_rejection() {
        let fixture = spawn_fixture(Behaviour::Normal, true).await;
        let engine = open(&fixture, true).await;
        engine.disconnect().await.unwrap();
        assert!(fixture.commands.await.unwrap().contains(&"STARTTLS".into()));
        let fixture = spawn_fixture(Behaviour::Normal, false).await;
        let err = ImapEngine::connect(
            account(fixture.port),
            credential(),
            TlsMode::Implicit,
            ImapLimits::default(),
            &CancellationToken::new(),
            &[],
        )
        .await
        .err()
        .unwrap();
        assert_eq!(err, error("TLS", ProtocolError::TlsValidationFailed));
    }

    #[tokio::test]
    async fn starttls_unavailable_never_sends_login() {
        let fixture = spawn_fixture(Behaviour::NoStartTls, true).await;
        let err = ImapEngine::connect(
            account(fixture.port),
            credential(),
            TlsMode::StartTls,
            ImapLimits::default(),
            &CancellationToken::new(),
            std::slice::from_ref(&fixture.root),
        )
        .await
        .err()
        .unwrap();
        assert_eq!(err, rejected("STARTTLS unavailable"));
        let commands = fixture.commands.await.unwrap();
        assert_eq!(commands, vec!["CAPABILITY"]);
    }

    #[tokio::test]
    async fn uidvalidity_change_invalidates_the_connection() {
        let fixture = spawn_fixture(Behaviour::ChangedValidity, false).await;
        let mut engine = open(&fixture, false).await;
        let locator = examined(&mut engine).await;
        let err = engine
            .examine(locator.mailbox.clone(), &CancellationToken::new())
            .await
            .err()
            .unwrap();
        assert_eq!(err, CoreError::InvalidIdentity("UIDVALIDITY changed"));
        assert!(engine.session.is_none());
        assert!(engine.checked_locator(&locator).is_err());
    }

    #[tokio::test]
    async fn errors_are_redacted_and_connection_is_discarded() {
        let fixture = spawn_fixture(Behaviour::RejectLogin, false).await;
        let err = ImapEngine::connect(
            account(fixture.port),
            credential(),
            TlsMode::Implicit,
            ImapLimits::default(),
            &CancellationToken::new(),
            std::slice::from_ref(&fixture.root),
        )
        .await
        .err()
        .unwrap();
        assert_eq!(err, error("LOGIN", ProtocolError::AuthenticationRejected));
        assert!(!format!("{err:?}").contains("synthetic-secret"));
        assert!(!format!("{err}").contains("secret-would-leak"));
        let fixture = spawn_fixture(Behaviour::Disconnect, false).await;
        let mut engine = open(&fixture, false).await;
        assert!(
            engine
                .list_folders(&CancellationToken::new())
                .await
                .is_err()
        );
        let fixture = spawn_fixture(Behaviour::Malformed, false).await;
        let mut engine = open(&fixture, false).await;
        assert!(
            engine
                .list_folders(&CancellationToken::new())
                .await
                .is_err()
        );
        assert!(engine.session.is_none());
        assert!(
            engine
                .list_folders(&CancellationToken::new())
                .await
                .is_err()
        );
    }

    #[tokio::test]
    async fn gmail_extension_fetch_preserves_u64_and_labels() {
        let fixture = spawn_fixture(Behaviour::Normal, false).await;
        let mut engine = ImapEngine::connect(
            gmail_account(fixture.port),
            credential(),
            TlsMode::Implicit,
            ImapLimits::default(),
            &CancellationToken::new(),
            std::slice::from_ref(&fixture.root),
        )
        .await
        .unwrap();
        let mailbox =
            MailboxId::new(crate::model::AccountId::new(1).unwrap(), "INBOX".to_owned()).unwrap();
        engine
            .examine(mailbox.clone(), &CancellationToken::new())
            .await
            .unwrap();
        let rows = engine
            .list_metadata(0, 1, &CancellationToken::new())
            .await
            .unwrap();
        let gmail = rows[0].gmail().unwrap();
        assert_eq!(gmail.message_id.decimal(), "9007199254740993");
        assert_eq!(gmail.labels, vec!["\\Inbox", "\\Important", "日本語"]);
        assert_eq!(engine.capabilities().gmail_extension, Support::Verified);
        engine.disconnect().await.unwrap();
    }

    #[tokio::test]
    async fn cancellation_timeout_and_mutation_gate() {
        let fixture = spawn_fixture(Behaviour::Stall, false).await;
        let mut engine = open(&fixture, false).await;
        let cancel = CancellationToken::new();
        let another = cancel.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(20)).await;
            another.cancel();
        });
        assert!(engine.list_folders(&cancel).await.is_err());
        assert!(engine.session.is_none());
        assert!(
            engine
                .authorize(&RemoteOperation::Mutation(
                    crate::policy::RemoteMutation::ImapStore
                ))
                .is_err()
        );
        let fixture = spawn_fixture(Behaviour::Stall, false).await;
        let mut engine = ImapEngine::connect(
            account(fixture.port),
            credential(),
            TlsMode::Implicit,
            ImapLimits {
                command_timeout: Duration::from_millis(20),
                ..ImapLimits::default()
            },
            &CancellationToken::new(),
            std::slice::from_ref(&fixture.root),
        )
        .await
        .unwrap();
        assert_eq!(
            engine
                .list_folders(&CancellationToken::new())
                .await
                .err()
                .unwrap(),
            error("LIST", ProtocolError::Timeout)
        );
    }

    #[tokio::test]
    async fn large_raw_fetch_is_chunked_and_bounded() {
        let fixture = spawn_fixture(Behaviour::Normal, false).await;
        let mut engine = open(&fixture, false).await;
        let locator = examined(&mut engine).await;
        struct Count {
            bytes: u64,
        }
        impl AsyncWrite for Count {
            fn poll_write(
                mut self: Pin<&mut Self>,
                _: &mut Context<'_>,
                buf: &[u8],
            ) -> Poll<io::Result<usize>> {
                assert!(buf.len() <= CHUNK);
                self.bytes += buf.len() as u64;
                Poll::Ready(Ok(buf.len()))
            }
            fn poll_flush(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
                Poll::Ready(Ok(()))
            }
            fn poll_shutdown(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
                Poll::Ready(Ok(()))
            }
        }
        let mut sink = Count { bytes: 0 };
        let total = engine
            .stream_message(&locator, &mut sink, &CancellationToken::new())
            .await
            .unwrap();
        assert_eq!(total, 50 * 1024 * 1024 + 5);
        assert_eq!(sink.bytes, total);
        let attachment = AttachmentId::new(
            MessageLocator::Imap(locator),
            vec![NonZeroU32::new(1).unwrap()],
        )
        .unwrap();
        let mut part_sink = Count { bytes: 0 };
        assert_eq!(
            engine
                .stream_encoded_part(&attachment, &mut part_sink, &CancellationToken::new())
                .await
                .unwrap(),
            12
        );
        assert_eq!(part_sink.bytes, 12);
        engine.disconnect().await.unwrap();
    }

    #[tokio::test]
    async fn large_raw_fetch_reaches_a_file_without_whole_message_buffering() {
        use std::io::{Read, Seek, SeekFrom};

        let fixture = spawn_fixture(Behaviour::Normal, false).await;
        let mut engine = open(&fixture, false).await;
        let locator = examined(&mut engine).await;
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "mailscalpel-p02-{}-{unique}.eml",
            std::process::id()
        ));
        let mut output = tokio::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .await
            .unwrap();
        let written = engine
            .stream_message(&locator, &mut output, &CancellationToken::new())
            .await
            .unwrap();
        output.sync_all().await.unwrap();
        drop(output);
        assert_eq!(written, 50 * 1024 * 1024 + 5);
        let mut file = std::fs::File::open(&path).unwrap();
        assert_eq!(file.metadata().unwrap().len(), written);
        let mut sample = [0; 16];
        file.read_exact(&mut sample).unwrap();
        assert_eq!(sample, [b'x'; 16]);
        file.seek(SeekFrom::End(-16)).unwrap();
        file.read_exact(&mut sample).unwrap();
        assert_eq!(sample, [b'x'; 16]);
        file.seek(SeekFrom::Start(0)).unwrap();
        let mut block = [0; CHUNK];
        loop {
            let read = file.read(&mut block).unwrap();
            if read == 0 {
                break;
            }
            assert!(block[..read].iter().all(|byte| *byte == b'x'));
        }
        drop(file);
        std::fs::remove_file(path).unwrap();
        engine.disconnect().await.unwrap();
    }
}
