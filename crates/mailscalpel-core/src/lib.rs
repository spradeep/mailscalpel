// SPDX-License-Identifier: MPL-2.0
//! UI-independent mailbox identities, read-only policy, session paths and mock data.

pub mod auth;
pub mod capability;
pub mod error;
pub mod imap;
pub mod mock;
pub mod model;
pub mod paths;
pub mod policy;
pub mod provider;
pub mod session;
pub mod source;

/// Product name shown by both frontends.
pub const APP_NAME: &str = "MailScalpel";

/// A status line shared by the CLI and GUI.
pub const STARTUP_STATUS: &str = "P0.2 prototype — disconnected; CLI IMAP diagnostics available";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_status_is_explicitly_disconnected() {
        assert!(STARTUP_STATUS.contains("disconnected"));
    }
}
