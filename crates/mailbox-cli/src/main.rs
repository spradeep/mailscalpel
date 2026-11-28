// SPDX-License-Identifier: MPL-2.0
use clap::Parser;

/// Read-only mailbox toolkit prototype. No account or network commands yet.
#[derive(Parser)]
#[command(version, about)]
struct Cli {}

fn main() {
    Cli::parse();
    println!(
        "{}: {}",
        mailbox_core::APP_NAME,
        mailbox_core::STARTUP_STATUS
    );
}
