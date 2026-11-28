// SPDX-License-Identifier: MPL-2.0
use clap::Parser;

/// MailScalpel disconnected, read-only prototype. No account or network commands yet.
#[derive(Parser)]
#[command(version, about)]
struct Cli {}

fn main() {
    Cli::parse();
    println!(
        "{}: {}",
        mailscalpel_core::APP_NAME,
        mailscalpel_core::STARTUP_STATUS
    );
}
