// SPDX-License-Identifier: MPL-2.0
//! Fixed-command POP3 client. No public raw command or deletion path exists.

use std::{
    collections::{HashMap, HashSet},
    fmt,
    future::Future,
    io,
    num::{NonZeroU32, NonZeroU64},
    pin::Pin,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    task::{Context, Poll},
    time::Duration,
};

use rustls::{
    ClientConfig, RootCertStore,
    pki_types::{CertificateDer, ServerName},
};
use tokio::{
    io::{AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufReader, ReadBuf},
    net::TcpStream,
    time::timeout,
};
use tokio_rustls::{TlsConnector, client::TlsStream};
use tokio_util::sync::CancellationToken;

use crate::{
    auth::{AuthMethod, Credential},
    capability::{Pop3Capabilities, Support},
    error::{CoreError, ProtocolError},
    model::{
        AccountConfig, AccountId, MessageLocator, MessageSummary, MetadataCompleteness,
        Pop3Locator, Protocol,
    },
    policy::{ReadOnlyPolicy, ReadOperation, RemoteOperation},
};

const CONTROL_LINE: usize = 512;
const CONTROL_RESPONSE: usize = 8 * 1024 * 1024;
const CONTROL_ROWS: usize = 200_000;
const HEADER_LIMIT: usize = 64 * 1024;
const CHUNK: usize = 64 * 1024;
static NEXT_EPOCH: AtomicU64 = AtomicU64::new(1);

fn error(operation: &'static str, source: ProtocolError) -> CoreError {
    CoreError::Protocol {
        protocol: Protocol::Pop3,
        operation,
        source,
    }
}
fn malformed(operation: &'static str) -> CoreError {
    error(operation, ProtocolError::MalformedResponse)
}
fn disconnected(operation: &'static str) -> CoreError {
    error(operation, ProtocolError::Disconnected)
}
fn rejected(operation: &'static str) -> CoreError {
    error(operation, ProtocolError::Rejected)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Pop3TlsMode {
    Implicit,
    Stls,
}

#[derive(Clone, Copy, Debug)]
pub struct Pop3Limits {
    pub connect_timeout: Duration,
    pub command_timeout: Duration,
    pub transfer_timeout: Duration,
    pub max_export_bytes: u64,
}
impl Default for Pop3Limits {
    fn default() -> Self {
        Self {
            connect_timeout: Duration::from_secs(10),
            command_timeout: Duration::from_secs(30),
            transfer_timeout: Duration::from_secs(300),
            max_export_bytes: 1024 * 1024 * 1024,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Pop3MailboxStat {
    pub message_count: u32,
    pub total_size_bytes: u64,
}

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
            Self::Plain(socket) => Pin::new(socket).poll_read(cx, buf),
            Self::Tls(socket) => socket.as_mut().poll_read(cx, buf),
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
            Self::Plain(socket) => Pin::new(socket).poll_write(cx, bytes),
            Self::Tls(socket) => socket.as_mut().poll_write(cx, bytes),
        }
    }
    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Self::Plain(socket) => Pin::new(socket).poll_flush(cx),
            Self::Tls(socket) => socket.as_mut().poll_flush(cx),
        }
    }
    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Self::Plain(socket) => Pin::new(socket).poll_shutdown(cx),
            Self::Tls(socket) => socket.as_mut().poll_shutdown(cx),
        }
    }
}

struct Wire {
    reader: BufReader<Transport>,
}
impl fmt::Debug for Wire {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Wire([redacted])")
    }
}
enum StatusLine {
    Ok(Vec<u8>),
    Err,
}
impl Wire {
    fn new(transport: Transport) -> Self {
        Self {
            reader: BufReader::with_capacity(8192, transport),
        }
    }

    async fn send(&mut self, command: &[u8], operation: &'static str) -> Result<(), CoreError> {
        self.reader
            .get_mut()
            .write_all(command)
            .await
            .map_err(|_| disconnected(operation))
    }

    /// `fill_buf` is used with a checked limit; `read_until` would grow without bound.
    async fn line(&mut self, operation: &'static str) -> Result<Vec<u8>, CoreError> {
        let mut line = Vec::new();
        loop {
            let (used, complete) = {
                let available = self
                    .reader
                    .fill_buf()
                    .await
                    .map_err(|_| disconnected(operation))?;
                if available.is_empty() {
                    return Err(disconnected(operation));
                }
                let used = available
                    .iter()
                    .position(|byte| *byte == b'\n')
                    .map_or(available.len(), |at| at + 1);
                if line.len().saturating_add(used) > CONTROL_LINE {
                    return Err(malformed(operation));
                }
                line.extend_from_slice(&available[..used]);
                (used, line.last() == Some(&b'\n'))
            };
            self.reader.consume(used);
            if complete {
                if !line.ends_with(b"\r\n") || line[..line.len() - 2].contains(&b'\n') {
                    return Err(malformed(operation));
                }
                line.truncate(line.len() - 2);
                return Ok(line);
            }
        }
    }

    async fn status(&mut self, operation: &'static str) -> Result<StatusLine, CoreError> {
        self.reader
            .get_mut()
            .flush()
            .await
            .map_err(|_| disconnected(operation))?;
        let line = self.line(operation).await?;
        if line.starts_with(b"+OK") && (line.len() == 3 || line.get(3) == Some(&b' ')) {
            Ok(StatusLine::Ok(line[3..].to_vec()))
        } else if line.starts_with(b"-ERR") && (line.len() == 4 || line.get(4) == Some(&b' ')) {
            Ok(StatusLine::Err)
        } else {
            Err(malformed(operation))
        }
    }

    async fn control_lines(&mut self, operation: &'static str) -> Result<Vec<Vec<u8>>, CoreError> {
        let mut rows = Vec::new();
        let mut total = 0usize;
        loop {
            let mut line = self.line(operation).await?;
            if line == b"." {
                return Ok(rows);
            }
            if line.starts_with(b".") {
                if line.get(1) != Some(&b'.') {
                    return Err(malformed(operation));
                }
                line.remove(0);
            }
            total = total
                .checked_add(line.len() + 2)
                .ok_or_else(|| malformed(operation))?;
            if total > CONTROL_RESPONSE || rows.len() >= CONTROL_ROWS {
                return Err(malformed(operation));
            }
            rows.push(line);
        }
    }

    async fn capa(&mut self) -> Result<Option<Vec<Vec<u8>>>, CoreError> {
        self.send(b"CAPA\r\n", "CAPA").await?;
        match self.status("CAPA").await? {
            StatusLine::Ok(_) => self.control_lines("CAPA").await.map(Some),
            StatusLine::Err => Ok(None),
        }
    }
}

fn capabilities(lines: Option<&[Vec<u8>]>) -> Pop3Capabilities {
    let Some(lines) = lines else {
        return Pop3Capabilities {
            capa: Support::Unsupported,
            uidl: Support::Unknown,
            top: Support::Unknown,
        };
    };
    let has = |name: &[u8]| {
        lines.iter().any(|line| {
            line.split(|byte| *byte == b' ')
                .next()
                .is_some_and(|word| word.eq_ignore_ascii_case(name))
        })
    };
    Pop3Capabilities {
        capa: Support::Verified,
        uidl: if has(b"UIDL") {
            Support::Advertised
        } else {
            Support::Unsupported
        },
        top: if has(b"TOP") {
            Support::Advertised
        } else {
            Support::Unsupported
        },
    }
}

fn parse_decimal(value: &[u8], operation: &'static str) -> Result<u64, CoreError> {
    let text = std::str::from_utf8(value).map_err(|_| malformed(operation))?;
    if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(malformed(operation));
    }
    text.parse().map_err(|_| malformed(operation))
}
fn parse_number(value: &[u8], operation: &'static str) -> Result<NonZeroU32, CoreError> {
    let value = parse_decimal(value, operation)?;
    let value = u32::try_from(value).map_err(|_| malformed(operation))?;
    NonZeroU32::new(value).ok_or_else(|| malformed(operation))
}
fn words(line: &[u8]) -> Vec<&[u8]> {
    line.split(|byte| *byte == b' ')
        .filter(|word| !word.is_empty())
        .collect()
}
fn parse_stat(line: &[u8]) -> Result<Pop3MailboxStat, CoreError> {
    let parts = words(line);
    if parts.len() != 2 {
        return Err(malformed("STAT"));
    }
    Ok(Pop3MailboxStat {
        message_count: u32::try_from(parse_decimal(parts[0], "STAT")?)
            .map_err(|_| malformed("STAT"))?,
        total_size_bytes: parse_decimal(parts[1], "STAT")?,
    })
}
fn parse_list(line: &[u8], operation: &'static str) -> Result<(NonZeroU32, u64), CoreError> {
    let parts = words(line);
    if parts.len() != 2 {
        return Err(malformed(operation));
    }
    Ok((
        parse_number(parts[0], operation)?,
        parse_decimal(parts[1], operation)?,
    ))
}
fn parse_uidl(line: &[u8], operation: &'static str) -> Result<(NonZeroU32, String), CoreError> {
    let parts = words(line);
    if parts.len() != 2 || parts[1].is_empty() || parts[1].len() > 70 {
        return Err(malformed(operation));
    }
    if !parts[1].iter().all(|byte| (0x21..=0x7e).contains(byte)) {
        return Err(malformed(operation));
    }
    let uidl = std::str::from_utf8(parts[1])
        .map_err(|_| malformed(operation))?
        .to_owned();
    Ok((parse_number(parts[0], operation)?, uidl))
}

fn validate_user(username: &str) -> Result<(), CoreError> {
    if username.is_empty()
        || username.len() > 240
        || !username.bytes().all(|byte| (0x21..=0x7e).contains(&byte))
    {
        return Err(CoreError::InvalidAccount("POP3 username encoding"));
    }
    Ok(())
}
fn validate_secret(secret: &[u8]) -> Result<(), CoreError> {
    if secret.is_empty()
        || secret.len() > 248
        || !secret.iter().all(|byte| (0x20..=0x7e).contains(byte))
    {
        return Err(CoreError::InvalidAccount("POP3 credential encoding"));
    }
    Ok(())
}

type CommandFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, CoreError>> + 'a>>;

#[derive(Clone, Copy, Eq, PartialEq)]
enum FrameState {
    LineStart,
    Line,
    Dot,
    Cr,
    DotCr,
    Done,
}

fn framed_byte(
    state: &mut FrameState,
    byte: u8,
    output: &mut [u8; CHUNK + 2],
    filled: &mut usize,
    written: u64,
    limit: u64,
    operation: &'static str,
) -> Result<(), CoreError> {
    let mut emit = |part: u8| -> Result<(), CoreError> {
        if written
            .checked_add(*filled as u64)
            .and_then(|count| count.checked_add(1))
            .is_none_or(|count| count > limit)
        {
            return Err(malformed(operation));
        }
        output[*filled] = part;
        *filled += 1;
        Ok(())
    };
    match *state {
        FrameState::LineStart => match byte {
            b'.' => *state = FrameState::Dot,
            b'\r' => *state = FrameState::Cr,
            b'\n' => return Err(malformed(operation)),
            other => {
                emit(other)?;
                *state = FrameState::Line;
            }
        },
        FrameState::Dot => match byte {
            b'.' => {
                emit(b'.')?;
                *state = FrameState::Line;
            }
            b'\r' => *state = FrameState::DotCr,
            _ => return Err(malformed(operation)),
        },
        FrameState::Line => match byte {
            b'\r' => *state = FrameState::Cr,
            b'\n' => return Err(malformed(operation)),
            other => emit(other)?,
        },
        FrameState::Cr => {
            if byte != b'\n' {
                return Err(malformed(operation));
            }
            emit(b'\r')?;
            emit(b'\n')?;
            *state = FrameState::LineStart;
        }
        FrameState::DotCr => {
            if byte != b'\n' {
                return Err(malformed(operation));
            }
            *state = FrameState::Done;
        }
        FrameState::Done => return Err(malformed(operation)),
    }
    Ok(())
}

/// Consumes the exact terminator and leaves any later bytes in BufReader.
async fn stream_multiline<W: AsyncWrite + Unpin>(
    wire: &mut Wire,
    destination: &mut W,
    limit: u64,
    operation: &'static str,
) -> Result<u64, CoreError> {
    let mut state = FrameState::LineStart;
    let mut output = [0u8; CHUNK + 2];
    let mut filled = 0usize;
    let mut written = 0u64;
    loop {
        let (used, done) = {
            let available = wire
                .reader
                .fill_buf()
                .await
                .map_err(|_| disconnected(operation))?;
            if available.is_empty() {
                return Err(disconnected(operation));
            }
            let mut used = 0;
            while used < available.len() && filled < CHUNK && state != FrameState::Done {
                framed_byte(
                    &mut state,
                    available[used],
                    &mut output,
                    &mut filled,
                    written,
                    limit,
                    operation,
                )?;
                used += 1;
            }
            (used, state == FrameState::Done)
        };
        wire.reader.consume(used);
        if filled >= CHUNK || done {
            destination
                .write_all(&output[..filled])
                .await
                .map_err(|_| rejected("output destination"))?;
            written += filled as u64;
            filled = 0;
        }
        if done {
            return Ok(written);
        }
    }
}

struct MemorySink {
    bytes: Vec<u8>,
    max: usize,
}
impl AsyncWrite for MemorySink {
    fn poll_write(
        mut self: Pin<&mut Self>,
        _: &mut Context<'_>,
        bytes: &[u8],
    ) -> Poll<io::Result<usize>> {
        if self.bytes.len().saturating_add(bytes.len()) > self.max {
            return Poll::Ready(Err(io::Error::other("bounded POP3 buffer")));
        }
        self.bytes.extend_from_slice(bytes);
        Poll::Ready(Ok(bytes.len()))
    }
    fn poll_flush(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(Ok(()))
    }
    fn poll_shutdown(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(Ok(()))
    }
}

struct HeaderSink {
    bytes: Vec<u8>,
    complete: bool,
}
impl AsyncWrite for HeaderSink {
    fn poll_write(
        mut self: Pin<&mut Self>,
        _: &mut Context<'_>,
        bytes: &[u8],
    ) -> Poll<io::Result<usize>> {
        for &byte in bytes {
            if self.complete {
                break;
            }
            if self.bytes.len() >= HEADER_LIMIT {
                return Poll::Ready(Err(io::Error::other("POP3 header limit")));
            }
            self.bytes.push(byte);
            if self.bytes.ends_with(b"\r\n\r\n") {
                self.complete = true;
            }
        }
        Poll::Ready(Ok(bytes.len()))
    }
    fn poll_flush(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(Ok(()))
    }
    fn poll_shutdown(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(Ok(()))
    }
}

pub struct Pop3Engine {
    account: AccountConfig,
    epoch: NonZeroU64,
    wire: Option<Wire>,
    capabilities: Pop3Capabilities,
    known_sizes: HashMap<NonZeroU32, u64>,
    known_uidls: HashMap<NonZeroU32, String>,
    policy: ReadOnlyPolicy,
    limits: Pop3Limits,
}

impl Pop3Engine {
    /// Extra CA roots are for synthetic local tests; the CLI uses native OS roots only.
    pub async fn connect(
        account: AccountConfig,
        credential: Credential,
        tls_mode: Pop3TlsMode,
        limits: Pop3Limits,
        cancel: &CancellationToken,
        extra_roots: &[CertificateDer<'static>],
    ) -> Result<Self, CoreError> {
        if account.protocol() != Protocol::Pop3 {
            return Err(CoreError::InvalidAccount("POP3 protocol"));
        }
        if account.auth_method() != credential.method {
            return Err(CoreError::InvalidAccount("authentication method"));
        }
        if credential.method == AuthMethod::OAuth2 {
            return Err(CoreError::CapabilityUnavailable("POP3 OAuth2 login"));
        }
        validate_user(account.username())?;
        validate_secret(credential.secret.expose())?;

        let mut roots = RootCertStore::empty();
        let native = rustls_native_certs::load_native_certs();
        for certificate in native.certs {
            let _ = roots.add(certificate);
        }
        for certificate in extra_roots {
            roots
                .add(certificate.clone())
                .map_err(|_| error("TLS", ProtocolError::TlsValidationFailed))?;
        }
        if roots.is_empty() {
            return Err(error("TLS", ProtocolError::TlsValidationFailed));
        }
        let connector = TlsConnector::from(Arc::new(
            ClientConfig::builder()
                .with_root_certificates(roots)
                .with_no_client_auth(),
        ));
        let host = account.host().to_owned();
        let port = account.port();
        let domain = ServerName::try_from(host.clone())
            .map_err(|_| CoreError::InvalidAccount("TLS server name"))?;
        let username = account.username();
        let password = credential.secret.expose();
        let establish = async {
            let socket = TcpStream::connect((host.as_str(), port))
                .await
                .map_err(|_| disconnected("connect"))?;
            let transport = match tls_mode {
                Pop3TlsMode::Implicit => Transport::Tls(Box::pin(
                    connector
                        .connect(domain.clone(), socket)
                        .await
                        .map_err(|_| error("TLS", ProtocolError::TlsValidationFailed))?,
                )),
                Pop3TlsMode::Stls => Transport::Plain(socket),
            };
            let mut wire = Wire::new(transport);
            if !matches!(wire.status("greeting").await?, StatusLine::Ok(_)) {
                return Err(rejected("greeting"));
            }
            // CAPA is optional. No credentials are sent before verified TLS.
            let _ = wire.capa().await?;
            if tls_mode == Pop3TlsMode::Stls {
                wire.send(b"STLS\r\n", "STLS").await?;
                if !matches!(wire.status("STLS").await?, StatusLine::Ok(_)) {
                    return Err(rejected("STLS"));
                }
                if !wire.reader.buffer().is_empty() {
                    return Err(malformed("STLS buffered plaintext"));
                }
                let socket = match wire.reader.into_inner() {
                    Transport::Plain(socket) => socket,
                    Transport::Tls(_) => return Err(malformed("STLS transport")),
                };
                wire = Wire::new(Transport::Tls(Box::pin(
                    connector
                        .connect(domain, socket)
                        .await
                        .map_err(|_| error("TLS", ProtocolError::TlsValidationFailed))?,
                )));
            }
            let secure_caps = wire.capa().await?;
            wire.send(b"USER ", "USER").await?;
            wire.send(username.as_bytes(), "USER").await?;
            wire.send(b"\r\n", "USER").await?;
            if !matches!(wire.status("USER").await?, StatusLine::Ok(_)) {
                return Err(error("USER", ProtocolError::AuthenticationRejected));
            }
            wire.send(b"PASS ", "PASS").await?;
            wire.send(password, "PASS").await?;
            wire.send(b"\r\n", "PASS").await?;
            if !matches!(wire.status("PASS").await?, StatusLine::Ok(_)) {
                return Err(error("PASS", ProtocolError::AuthenticationRejected));
            }
            // Capabilities can change after authentication; never retain plaintext CAPA state.
            let after_auth = wire.capa().await?;
            Ok((
                wire,
                capabilities(after_auth.as_deref().or(secure_caps.as_deref())),
            ))
        };
        let (wire, capabilities) = tokio::select! {
            _ = cancel.cancelled() => return Err(disconnected("connect")),
            result = timeout(limits.connect_timeout, establish) => result.map_err(|_| error("connect", ProtocolError::Timeout))??,
        };
        let epoch = NonZeroU64::new(NEXT_EPOCH.fetch_add(1, Ordering::Relaxed))
            .ok_or(CoreError::InvalidState("allocate POP3 session identity"))?;
        Ok(Self {
            account,
            epoch,
            wire: Some(wire),
            capabilities,
            known_sizes: HashMap::new(),
            known_uidls: HashMap::new(),
            policy: ReadOnlyPolicy,
            limits,
        })
    }

    pub const fn capabilities(&self) -> Pop3Capabilities {
        self.capabilities
    }
    pub const fn session_epoch(&self) -> NonZeroU64 {
        self.epoch
    }
    pub fn authorize(&self, operation: &RemoteOperation) -> Result<(), CoreError> {
        self.policy.authorize(operation)
    }
    pub fn account_id(&self) -> AccountId {
        self.account.id()
    }

    fn authorize_mailbox(&self) -> Result<(), CoreError> {
        let inbox = crate::model::MailboxId::new(self.account.id(), "INBOX".into())?;
        self.authorize(&RemoteOperation::Read(ReadOperation::ListMessages(inbox)))
    }
    fn checked_locator(&self, locator: &Pop3Locator) -> Result<(), CoreError> {
        if locator.account() != self.account.id() || locator.session_epoch() != self.epoch {
            return Err(CoreError::InvalidIdentity("stale POP3 locator"));
        }
        if let (Some(expected), Some(actual)) = (
            locator.uidl(),
            self.known_uidls
                .get(&locator.message_number())
                .map(String::as_str),
        ) && expected != actual
        {
            return Err(CoreError::InvalidIdentity("POP3 UIDL changed"));
        }
        Ok(())
    }

    async fn run<T>(
        &mut self,
        operation: &'static str,
        cancel: &CancellationToken,
        action: impl for<'a> FnOnce(&'a mut Wire) -> CommandFuture<'a, T>,
    ) -> Result<T, CoreError> {
        let mut wire = self.wire.take().ok_or_else(|| disconnected(operation))?;
        let result = tokio::select! {
            _ = cancel.cancelled() => Err(disconnected(operation)),
            outcome = timeout(self.limits.command_timeout, action(&mut wire)) => outcome.map_err(|_| error(operation, ProtocolError::Timeout))?,
        };
        if result.is_ok() {
            self.wire = Some(wire);
        }
        result
    }

    pub async fn stat(&mut self, cancel: &CancellationToken) -> Result<Pop3MailboxStat, CoreError> {
        self.authorize_mailbox()?;
        self.run("STAT", cancel, |wire| {
            Box::pin(async move {
                wire.send(b"STAT\r\n", "STAT").await?;
                match wire.status("STAT").await? {
                    StatusLine::Ok(text) => parse_stat(&text),
                    StatusLine::Err => Err(rejected("STAT")),
                }
            })
        })
        .await
    }

    pub async fn noop(&mut self, cancel: &CancellationToken) -> Result<(), CoreError> {
        self.authorize_mailbox()?;
        self.run("NOOP", cancel, |wire| {
            Box::pin(async move {
                wire.send(b"NOOP\r\n", "NOOP").await?;
                match wire.status("NOOP").await? {
                    StatusLine::Ok(_) => Ok(()),
                    StatusLine::Err => Err(rejected("NOOP")),
                }
            })
        })
        .await
    }

    async fn list_sizes(
        &mut self,
        cancel: &CancellationToken,
    ) -> Result<HashMap<NonZeroU32, u64>, CoreError> {
        self.run("LIST", cancel, |wire| {
            Box::pin(async move {
                wire.send(b"LIST\r\n", "LIST").await?;
                if !matches!(wire.status("LIST").await?, StatusLine::Ok(_)) {
                    return Err(rejected("LIST"));
                }
                let lines = wire.control_lines("LIST").await?;
                let mut sizes = HashMap::with_capacity(lines.len());
                for line in lines {
                    let (number, size) = parse_list(&line, "LIST")?;
                    if sizes.insert(number, size).is_some() {
                        return Err(malformed("LIST duplicate"));
                    }
                }
                Ok(sizes)
            })
        })
        .await
    }

    async fn uidls(
        &mut self,
        cancel: &CancellationToken,
    ) -> Result<Option<HashMap<NonZeroU32, String>>, CoreError> {
        if self.capabilities.uidl == Support::Unsupported {
            return Ok(None);
        }
        let result = self
            .run("UIDL", cancel, |wire| {
                Box::pin(async move {
                    wire.send(b"UIDL\r\n", "UIDL").await?;
                    if !matches!(wire.status("UIDL").await?, StatusLine::Ok(_)) {
                        return Ok(None);
                    }
                    let lines = wire.control_lines("UIDL").await?;
                    let mut uidls = HashMap::with_capacity(lines.len());
                    let mut unique = HashSet::new();
                    for line in lines {
                        let (number, uidl) = parse_uidl(&line, "UIDL")?;
                        if !unique.insert(uidl.clone()) || uidls.insert(number, uidl).is_some() {
                            return Err(malformed("UIDL duplicate"));
                        }
                    }
                    Ok(Some(uidls))
                })
            })
            .await?;
        self.capabilities.uidl = if result.is_some() {
            Support::Verified
        } else {
            Support::Unsupported
        };
        Ok(result)
    }

    /// Level 0: size and optional UIDL only. No TOP or RETR is sent.
    pub async fn list_metadata(
        &mut self,
        first: usize,
        count: usize,
        cancel: &CancellationToken,
    ) -> Result<Vec<MessageSummary>, CoreError> {
        self.authorize_mailbox()?;
        if count == 0 || count > 100 {
            return Err(CoreError::InvalidState("request 1..100 POP3 metadata rows"));
        }
        let stat = self.stat(cancel).await?;
        if stat.message_count as usize > CONTROL_ROWS {
            return Err(malformed("STAT count limit"));
        }
        let sizes = self.list_sizes(cancel).await?;
        if sizes.len() != stat.message_count as usize {
            self.wire = None;
            return Err(malformed("LIST count"));
        }
        let uidls = self.uidls(cancel).await?.unwrap_or_default();
        if !uidls.keys().all(|number| sizes.contains_key(number)) {
            self.wire = None;
            return Err(malformed("UIDL number"));
        }
        self.known_sizes = sizes.clone();
        self.known_uidls = uidls.clone();
        let mut entries = sizes.into_iter().collect::<Vec<_>>();
        entries.sort_by_key(|(number, _)| *number);
        entries
            .into_iter()
            .skip(first)
            .take(count)
            .map(|(number, size)| {
                let locator = Pop3Locator::new(
                    self.account.id(),
                    self.epoch,
                    number,
                    uidls.get(&number).cloned(),
                )?;
                let mut summary = MessageSummary::new(MessageLocator::Pop3(locator));
                summary.size_bytes = Some(size);
                Ok(summary)
            })
            .collect()
    }

    /// Refreshes one sequence number in this connection before exposing it as a locator.
    pub async fn message(
        &mut self,
        number: NonZeroU32,
        cancel: &CancellationToken,
    ) -> Result<MessageSummary, CoreError> {
        self.authorize_mailbox()?;
        let command = format!("LIST {number}\r\n");
        let size = self
            .run("LIST one", cancel, move |wire| {
                Box::pin(async move {
                    wire.send(command.as_bytes(), "LIST one").await?;
                    match wire.status("LIST one").await? {
                        StatusLine::Ok(line) => {
                            let (returned, size) = parse_list(&line, "LIST one")?;
                            if returned != number {
                                return Err(malformed("LIST one number"));
                            }
                            Ok(size)
                        }
                        StatusLine::Err => Err(rejected("LIST one")),
                    }
                })
            })
            .await?;
        self.known_sizes.insert(number, size);
        let uidl = self.uidl_one(number, cancel).await?;
        if let Some(value) = &uidl {
            self.known_uidls.insert(number, value.clone());
        }
        let locator = Pop3Locator::new(self.account.id(), self.epoch, number, uidl)?;
        let mut summary = MessageSummary::new(MessageLocator::Pop3(locator));
        summary.size_bytes = Some(size);
        Ok(summary)
    }

    async fn uidl_one(
        &mut self,
        number: NonZeroU32,
        cancel: &CancellationToken,
    ) -> Result<Option<String>, CoreError> {
        if self.capabilities.uidl == Support::Unsupported {
            return Ok(None);
        }
        let command = format!("UIDL {number}\r\n");
        let uidl = self
            .run("UIDL one", cancel, move |wire| {
                Box::pin(async move {
                    wire.send(command.as_bytes(), "UIDL one").await?;
                    match wire.status("UIDL one").await? {
                        StatusLine::Ok(line) => {
                            let (returned, uidl) = parse_uidl(&line, "UIDL one")?;
                            if returned != number {
                                return Err(malformed("UIDL one number"));
                            }
                            Ok(Some(uidl))
                        }
                        StatusLine::Err => Ok(None),
                    }
                })
            })
            .await?;
        self.capabilities.uidl = if uidl.is_some() {
            Support::Verified
        } else {
            Support::Unsupported
        };
        Ok(uidl)
    }

    /// UIDL is resolved to a fresh sequence number in this session, never reused from storage.
    pub async fn resolve_uidl(
        &mut self,
        uidl: &str,
        cancel: &CancellationToken,
    ) -> Result<Pop3Locator, CoreError> {
        self.authorize_mailbox()?;
        if uidl.is_empty() || uidl.len() > 70 {
            return Err(CoreError::InvalidIdentity("POP3 UIDL"));
        }
        let found = self
            .uidls(cancel)
            .await?
            .ok_or(CoreError::CapabilityUnavailable("POP3 UIDL"))?
            .into_iter()
            .find(|(_, value)| value == uidl)
            .ok_or(CoreError::InvalidIdentity("POP3 UIDL not found"))?;
        self.known_uidls.insert(found.0, found.1.clone());
        Pop3Locator::new(self.account.id(), self.epoch, found.0, Some(found.1))
    }

    async fn top(
        &mut self,
        locator: &Pop3Locator,
        body_lines: u32,
        cancel: &CancellationToken,
    ) -> Result<Option<Vec<u8>>, CoreError> {
        self.checked_locator(locator)?;
        self.authorize(&RemoteOperation::Read(ReadOperation::PreviewText(
            MessageLocator::Pop3(locator.clone()),
        )))?;
        if self.capabilities.top == Support::Unsupported {
            return Ok(None);
        }
        let command = format!("TOP {} {body_lines}\r\n", locator.message_number());
        let content = self
            .run("TOP", cancel, move |wire| {
                Box::pin(async move {
                    wire.send(command.as_bytes(), "TOP").await?;
                    if !matches!(wire.status("TOP").await?, StatusLine::Ok(_)) {
                        return Ok(None);
                    }
                    let mut sink = MemorySink {
                        bytes: Vec::new(),
                        max: HEADER_LIMIT,
                    };
                    stream_multiline(wire, &mut sink, HEADER_LIMIT as u64, "TOP").await?;
                    Ok(Some(sink.bytes))
                })
            })
            .await?;
        self.capabilities.top = if content.is_some() {
            Support::Verified
        } else {
            Support::Unsupported
        };
        Ok(content)
    }

    /// Level 1: TOP only. There is no implicit full-message fallback.
    pub async fn headers(
        &mut self,
        locator: &Pop3Locator,
        cancel: &CancellationToken,
    ) -> Result<Vec<u8>, CoreError> {
        self.top(locator, 0, cancel)
            .await?
            .ok_or(CoreError::CapabilityUnavailable("POP3 TOP"))
    }

    /// `allow_retr` is an explicit caller decision to download a whole message for its headers.
    pub async fn headers_with_retr_fallback(
        &mut self,
        locator: &Pop3Locator,
        allow_retr: bool,
        cancel: &CancellationToken,
    ) -> Result<Vec<u8>, CoreError> {
        if let Some(headers) = self.top(locator, 0, cancel).await? {
            return Ok(headers);
        }
        if !allow_retr {
            return Err(CoreError::CapabilityUnavailable("POP3 TOP"));
        }
        let mut sink = HeaderSink {
            bytes: Vec::new(),
            complete: false,
        };
        self.stream_message(locator, &mut sink, cancel).await?;
        if !sink.complete {
            return Err(malformed("RETR headers"));
        }
        Ok(sink.bytes)
    }

    /// Bounded TOP preview; MIME/HTML decoding is deferred beyond P0.3.
    pub async fn preview_text(
        &mut self,
        locator: &Pop3Locator,
        cancel: &CancellationToken,
    ) -> Result<String, CoreError> {
        let content = self
            .top(locator, 20, cancel)
            .await?
            .ok_or(CoreError::CapabilityUnavailable("POP3 TOP"))?;
        let start = content
            .windows(4)
            .position(|part| part == b"\r\n\r\n")
            .map(|at| at + 4)
            .ok_or_else(|| malformed("TOP preview"))?;
        Ok(String::from_utf8_lossy(&content[start..])
            .chars()
            .filter(|ch| !ch.is_control() || *ch == '\n' || *ch == '\r' || *ch == '\t')
            .collect())
    }

    /// Level 2: complete, dot-unstuffed RETR to a caller-owned destination.
    pub async fn stream_message<W: AsyncWrite + Unpin>(
        &mut self,
        locator: &Pop3Locator,
        destination: &mut W,
        cancel: &CancellationToken,
    ) -> Result<u64, CoreError> {
        self.checked_locator(locator)?;
        self.authorize(&RemoteOperation::Read(ReadOperation::PreviewText(
            MessageLocator::Pop3(locator.clone()),
        )))?;
        let expected = if let Some(size) = self.known_sizes.get(&locator.message_number()) {
            *size
        } else {
            let summary = self.message(locator.message_number(), cancel).await?;
            summary.size_bytes.ok_or_else(|| malformed("LIST size"))?
        };
        if expected > self.limits.max_export_bytes {
            return Err(malformed("RETR export limit"));
        }
        let mut wire = self.wire.take().ok_or_else(|| disconnected("RETR"))?;
        let command = format!("RETR {}\r\n", locator.message_number());
        let transfer = async {
            wire.send(command.as_bytes(), "RETR").await?;
            if !matches!(wire.status("RETR").await?, StatusLine::Ok(_)) {
                return Err(rejected("RETR"));
            }
            stream_multiline(&mut wire, destination, self.limits.max_export_bytes, "RETR").await
        };
        let result = tokio::select! {
            _ = cancel.cancelled() => Err(disconnected("RETR")),
            outcome = timeout(self.limits.transfer_timeout, transfer) => outcome.map_err(|_| error("RETR", ProtocolError::Timeout))?,
        };
        match result {
            Ok(bytes) if bytes == expected => {
                self.wire = Some(wire);
                Ok(bytes)
            }
            Ok(_) => Err(malformed("RETR size mismatch")),
            Err(reason) => Err(reason),
        }
    }

    pub async fn disconnect(mut self) -> Result<(), CoreError> {
        if let Some(mut wire) = self.wire.take() {
            let quit = async {
                wire.send(b"QUIT\r\n", "QUIT").await?;
                match wire.status("QUIT").await? {
                    StatusLine::Ok(_) => Ok(()),
                    StatusLine::Err => Err(rejected("QUIT")),
                }
            };
            timeout(self.limits.command_timeout, quit)
                .await
                .map_err(|_| error("QUIT", ProtocolError::Timeout))??;
        }
        Ok(())
    }
}

/// Minimal raw-header extraction for progressive POP3 metadata.
pub fn apply_headers(summary: &mut MessageSummary, content: &[u8]) -> Result<(), CoreError> {
    if summary.locator.protocol() != Protocol::Pop3 {
        return Err(CoreError::InvalidIdentity("POP3 headers"));
    }
    if content.len() > HEADER_LIMIT {
        return Err(malformed("TOP header limit"));
    }
    let end = content
        .windows(4)
        .position(|part| part == b"\r\n\r\n")
        .ok_or_else(|| malformed("TOP headers"))?;
    for line in content[..end].split(|byte| *byte == b'\n') {
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        let Some((name, value)) = line.split_once(|byte| *byte == b':') else {
            continue;
        };
        let value = String::from_utf8_lossy(value)
            .trim()
            .chars()
            .filter(|ch| !ch.is_control())
            .take(4096)
            .collect::<String>();
        if name.eq_ignore_ascii_case(b"From") && summary.from.is_none() {
            summary.from = Some(value);
        } else if name.eq_ignore_ascii_case(b"Subject") && summary.subject.is_none() {
            summary.subject = Some(value);
        } else if name.eq_ignore_ascii_case(b"Date") && summary.header_date.is_none() {
            summary.header_date = Some(value);
        }
    }
    summary.completeness = MetadataCompleteness::Headers;
    Ok(())
}
