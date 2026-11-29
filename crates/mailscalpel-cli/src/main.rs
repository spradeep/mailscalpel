// SPDX-License-Identifier: MPL-2.0
use std::{
    io::{self, Write},
    num::NonZeroU32,
};

use clap::{Parser, Subcommand};
use mailscalpel_core::{
    auth::{AuthMethod, Credential, Secret},
    imap::{ImapEngine, ImapLimits, TlsMode},
    model::{AccountConfig, AccountId, ImapLocator, MailboxId, Protocol},
    provider::ProviderKind,
};
use tokio_util::sync::CancellationToken;

/// MailScalpel disconnected GUI and read-only diagnostic IMAP CLI.
#[derive(Parser)]
#[command(version, about)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Test a verified-TLS login, then disconnect.
    Connect(ImapArgs),
    /// List folders and server SPECIAL-USE attributes.
    Folders(ImapArgs),
    /// List up to 100 message summaries from a folder.
    Messages {
        #[command(flatten)]
        imap: ImapArgs,
        #[arg(long)]
        folder: String,
        #[arg(long, default_value_t = 0)]
        first: usize,
        #[arg(long, default_value_t = 25)]
        count: usize,
    },
    /// Inspect one message's headers through BODY.PEEK.
    Headers {
        #[command(flatten)]
        imap: ImapArgs,
        #[arg(long)]
        folder: String,
        #[arg(long)]
        uid: NonZeroU32,
    },
}

#[derive(clap::Args)]
struct ImapArgs {
    #[arg(long)]
    host: String,
    #[arg(long, default_value_t = 993)]
    port: u16,
    #[arg(long)]
    username: String,
    /// Require a verified STARTTLS upgrade before sending credentials.
    #[arg(long)]
    starttls: bool,
    /// Label the prompted secret as an app password; no secret is passed in arguments.
    #[arg(long)]
    app_password: bool,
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

async fn run(command: Command) -> Result<(), Box<dyn std::error::Error>> {
    let args = match &command {
        Command::Connect(args) | Command::Folders(args) => args,
        Command::Messages { imap, .. } | Command::Headers { imap, .. } => imap,
    };
    let method = if args.app_password {
        AuthMethod::AppPassword
    } else {
        AuthMethod::Password
    };
    let id = AccountId::new(1)?;
    let account = AccountConfig::new(
        id,
        Protocol::Imap,
        ProviderKind::GenericImap,
        args.host.clone(),
        args.port,
        args.username.clone(),
        String::new(),
        method,
    )?;
    let password = rpassword::prompt_password("IMAP password: ")?;
    let credential = Credential {
        method,
        secret: Secret::new(password.into_bytes())?,
    };
    let mode = if args.starttls {
        TlsMode::StartTls
    } else {
        TlsMode::Implicit
    };
    let cancel = CancellationToken::new();
    let mut engine = ImapEngine::connect(
        account,
        credential,
        mode,
        ImapLimits::default(),
        &cancel,
        &[],
    )
    .await?;
    match command {
        Command::Connect(_) => println!("Verified TLS connection and login succeeded."),
        Command::Folders(_) => {
            for folder in engine.list_folders(&cancel).await? {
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
            ..
        } => {
            let selected = engine.examine(MailboxId::new(id, folder)?, &cancel).await?;
            println!(
                "UIDVALIDITY={} EXISTS={}",
                selected.uid_validity, selected.exists
            );
            for row in engine.list_metadata(first, count, &cancel).await? {
                if let mailscalpel_core::model::MessageLocator::Imap(loc) = row.locator {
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
        Command::Headers { folder, uid, .. } => {
            let selected = engine.examine(MailboxId::new(id, folder)?, &cancel).await?;
            let locator = ImapLocator {
                mailbox: selected.id,
                uid_validity: selected.uid_validity,
                uid,
            };
            let headers = engine.headers(&locator, &cancel).await?;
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
