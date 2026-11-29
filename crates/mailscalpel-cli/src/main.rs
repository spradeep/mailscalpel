// SPDX-License-Identifier: MPL-2.0
use std::{
    io::{self, Write},
    num::NonZeroU32,
};

use clap::{Parser, Subcommand, ValueEnum};
use mailscalpel_core::{
    auth::{AuthMethod, Credential, Secret},
    imap::{ImapEngine, ImapLimits, TlsMode},
    model::{AccountConfig, AccountId, ImapLocator, MailboxId, MessageLocator, Protocol},
    pop3::{Pop3Engine, Pop3Limits, Pop3TlsMode, apply_headers},
    provider::ProviderKind,
};
use tokio_util::sync::CancellationToken;

/// MailScalpel disconnected GUI and read-only diagnostic IMAP/POP3 CLI.
#[derive(Parser)]
#[command(version, about)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Clone, Copy, Default, ValueEnum)]
enum CliProtocol {
    #[default]
    Imap,
    Pop3,
}

#[derive(clap::Args)]
struct ConnectionArgs {
    /// IMAP is the backward-compatible default.
    #[arg(long, value_enum, default_value_t = CliProtocol::Imap)]
    protocol: CliProtocol,
    #[arg(long)]
    host: String,
    /// Defaults: IMAP 993/143 and POP3 995/110, depending on --starttls.
    #[arg(long)]
    port: Option<u16>,
    #[arg(long)]
    username: String,
    /// Require an IMAP STARTTLS or POP3 STLS upgrade before authentication.
    #[arg(long)]
    starttls: bool,
    /// Label the prompted secret as an app password; no password argument exists.
    #[arg(long)]
    app_password: bool,
}

#[derive(Subcommand)]
enum Command {
    /// Test verified TLS and authentication, then disconnect.
    Connect(ConnectionArgs),
    /// List IMAP folders or the single virtual POP3 Inbox.
    Folders(ConnectionArgs),
    /// List up to 100 IMAP or POP3 message summaries.
    Messages {
        #[command(flatten)]
        connection: ConnectionArgs,
        /// Required for IMAP; POP3 accepts only the virtual INBOX.
        #[arg(long)]
        folder: Option<String>,
        #[arg(long, default_value_t = 0)]
        first: usize,
        #[arg(long, default_value_t = 25)]
        count: usize,
        /// POP3 Level 1: fetch each displayed header with TOP.
        #[arg(long)]
        fetch_headers: bool,
    },
    /// Inspect IMAP UID headers or POP3 sequence-number/UIDL headers.
    Headers {
        #[command(flatten)]
        connection: ConnectionArgs,
        #[arg(long)]
        folder: Option<String>,
        /// IMAP UID only.
        #[arg(long)]
        uid: Option<NonZeroU32>,
        /// POP3 session-specific number; may change on the next connection.
        #[arg(long)]
        message_number: Option<NonZeroU32>,
        /// POP3 UIDL, resolved to a fresh number in this connection.
        #[arg(long)]
        uidl: Option<String>,
        /// If TOP is unavailable, explicitly permit downloading the full POP3 message.
        #[arg(long)]
        allow_retr_fallback: bool,
    },
}

#[tokio::main]
async fn main() {
    let cli = Cli::parse();
    let result = match cli.command {
        None => {
            println!(
                "{}: {}",
                mailscalpel_core::APP_NAME,
                mailscalpel_core::STARTUP_STATUS
            );
            Ok(())
        }
        Some(command) => run(command).await,
    };
    if let Err(reason) = result {
        eprintln!("MailScalpel: {reason}");
        std::process::exit(1);
    }
}

fn invalid(reason: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, reason)
}
fn command_args(command: &Command) -> &ConnectionArgs {
    match command {
        Command::Connect(args) | Command::Folders(args) => args,
        Command::Messages { connection, .. } | Command::Headers { connection, .. } => connection,
    }
}
fn port(args: &ConnectionArgs) -> u16 {
    args.port.unwrap_or(match (args.protocol, args.starttls) {
        (CliProtocol::Imap, false) => 993,
        (CliProtocol::Imap, true) => 143,
        (CliProtocol::Pop3, false) => 995,
        (CliProtocol::Pop3, true) => 110,
    })
}
fn inbox_only(folder: Option<&str>) -> Result<(), io::Error> {
    if folder.is_some_and(|name| !name.eq_ignore_ascii_case("INBOX")) {
        return Err(invalid("POP3 has only a virtual INBOX"));
    }
    Ok(())
}

async fn run(command: Command) -> Result<(), Box<dyn std::error::Error>> {
    let args = command_args(&command);
    let method = if args.app_password {
        AuthMethod::AppPassword
    } else {
        AuthMethod::Password
    };
    let protocol = match args.protocol {
        CliProtocol::Imap => Protocol::Imap,
        CliProtocol::Pop3 => Protocol::Pop3,
    };
    let provider = match protocol {
        Protocol::Imap => ProviderKind::GenericImap,
        Protocol::Pop3 => ProviderKind::GenericPop3,
    };
    let account_id = AccountId::new(1)?;
    let account = AccountConfig::new(
        account_id,
        protocol,
        provider,
        args.host.clone(),
        port(args),
        args.username.clone(),
        String::new(),
        method,
    )?;
    let prompt = match protocol {
        Protocol::Imap => "IMAP password: ",
        Protocol::Pop3 => "POP3 password: ",
    };
    let password = rpassword::prompt_password(prompt)?;
    let credential = Credential {
        method,
        secret: Secret::new(password.into_bytes())?,
    };
    let cancel = CancellationToken::new();
    match protocol {
        Protocol::Imap => run_imap(command, account, credential, account_id, &cancel).await,
        Protocol::Pop3 => run_pop3(command, account, credential, &cancel).await,
    }
}

async fn run_imap(
    command: Command,
    account: AccountConfig,
    credential: Credential,
    account_id: AccountId,
    cancel: &CancellationToken,
) -> Result<(), Box<dyn std::error::Error>> {
    let mode = if command_args(&command).starttls {
        TlsMode::StartTls
    } else {
        TlsMode::Implicit
    };
    let mut engine = ImapEngine::connect(
        account,
        credential,
        mode,
        ImapLimits::default(),
        cancel,
        &[],
    )
    .await?;
    match command {
        Command::Connect(_) => println!("Verified TLS connection and login succeeded."),
        Command::Folders(_) => {
            for folder in engine.list_folders(cancel).await? {
                println!(
                    "{}\t{}",
                    clean(folder.id.name()),
                    folder.attributes.join(",")
                );
            }
        }
        Command::Messages {
            folder,
            first,
            count,
            fetch_headers,
            ..
        } => {
            if fetch_headers {
                return Err(invalid(
                    "--fetch-headers is for POP3; IMAP already fetches envelope metadata",
                )
                .into());
            }
            let folder = folder.ok_or_else(|| invalid("IMAP messages require --folder"))?;
            let selected = engine
                .examine(MailboxId::new(account_id, folder)?, cancel)
                .await?;
            println!(
                "UIDVALIDITY={} EXISTS={}",
                selected.uid_validity, selected.exists
            );
            for row in engine.list_metadata(first, count, cancel).await? {
                if let MessageLocator::Imap(loc) = row.locator {
                    println!(
                        "UID={} SIZE={} READ={} FROM={} SUBJECT={} DATE={}",
                        loc.uid,
                        row.size_bytes.map_or_else(|| "?".into(), |n| n.to_string()),
                        row.read.map_or_else(|| "?".into(), |n| n.to_string()),
                        clean(row.from.as_deref().unwrap_or("?")),
                        clean(row.subject.as_deref().unwrap_or("?")),
                        clean(row.internal_date.as_deref().unwrap_or("?"))
                    );
                }
            }
        }
        Command::Headers {
            folder,
            uid,
            message_number,
            uidl,
            allow_retr_fallback,
            ..
        } => {
            if message_number.is_some() || uidl.is_some() || allow_retr_fallback {
                return Err(invalid("POP3 header options cannot be used with IMAP").into());
            }
            let folder = folder.ok_or_else(|| invalid("IMAP headers require --folder"))?;
            let uid = uid.ok_or_else(|| invalid("IMAP headers require --uid"))?;
            let selected = engine
                .examine(MailboxId::new(account_id, folder)?, cancel)
                .await?;
            let locator = ImapLocator {
                mailbox: selected.id,
                uid_validity: selected.uid_validity,
                uid,
            };
            let headers = engine.headers(&locator, cancel).await?;
            io::stdout().write_all(clean(&String::from_utf8_lossy(&headers)).as_bytes())?;
        }
    }
    engine.disconnect().await?;
    Ok(())
}

async fn run_pop3(
    command: Command,
    account: AccountConfig,
    credential: Credential,
    cancel: &CancellationToken,
) -> Result<(), Box<dyn std::error::Error>> {
    let mode = if command_args(&command).starttls {
        Pop3TlsMode::Stls
    } else {
        Pop3TlsMode::Implicit
    };
    let mut engine = Pop3Engine::connect(
        account,
        credential,
        mode,
        Pop3Limits::default(),
        cancel,
        &[],
    )
    .await?;
    match command {
        Command::Connect(_) => println!("Verified TLS connection and POP3 login succeeded."),
        Command::Folders(_) => {
            let stat = engine.stat(cancel).await?;
            println!(
                "INBOX (virtual)\tCOUNT={} TOTAL_SIZE={}",
                stat.message_count, stat.total_size_bytes
            );
        }
        Command::Messages {
            folder,
            first,
            count,
            fetch_headers,
            ..
        } => {
            inbox_only(folder.as_deref())?;
            let stat = engine.stat(cancel).await?;
            println!(
                "INBOX (virtual) COUNT={} TOTAL_SIZE={}",
                stat.message_count, stat.total_size_bytes
            );
            for mut row in engine.list_metadata(first, count, cancel).await? {
                let MessageLocator::Pop3(locator) = &row.locator else {
                    return Err(invalid("unexpected POP3 identity").into());
                };
                let locator = locator.clone();
                if fetch_headers {
                    let headers = engine.headers(&locator, cancel).await?;
                    apply_headers(&mut row, &headers)?;
                }
                println!(
                    "NUMBER={} UIDL={} SIZE={} FROM={} SUBJECT={} DATE={}",
                    locator.message_number(),
                    clean(locator.uidl().unwrap_or("?")),
                    row.size_bytes.map_or_else(|| "?".into(), |n| n.to_string()),
                    clean(row.from.as_deref().unwrap_or("?")),
                    clean(row.subject.as_deref().unwrap_or("?")),
                    clean(row.header_date.as_deref().unwrap_or("?")),
                );
            }
        }
        Command::Headers {
            folder,
            uid,
            message_number,
            uidl,
            allow_retr_fallback,
            ..
        } => {
            inbox_only(folder.as_deref())?;
            if uid.is_some() || message_number.is_some() == uidl.is_some() {
                return Err(invalid(
                    "POP3 headers require exactly one of --message-number or --uidl",
                )
                .into());
            }
            let locator = if let Some(number) = message_number {
                let row = engine.message(number, cancel).await?;
                let MessageLocator::Pop3(locator) = row.locator else {
                    return Err(invalid("unexpected POP3 identity").into());
                };
                locator
            } else {
                engine
                    .resolve_uidl(
                        uidl.as_deref().ok_or_else(|| invalid("missing UIDL"))?,
                        cancel,
                    )
                    .await?
            };
            let headers = engine
                .headers_with_retr_fallback(&locator, allow_retr_fallback, cancel)
                .await?;
            io::stdout().write_all(clean(&String::from_utf8_lossy(&headers)).as_bytes())?;
        }
    }
    engine.disconnect().await?;
    Ok(())
}

fn clean(text: &str) -> String {
    text.chars()
        .filter(|ch| !ch.is_control() || *ch == '\n' || *ch == '\r' || *ch == '\t')
        .collect()
}
