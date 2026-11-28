// SPDX-License-Identifier: MPL-2.0
//! Shared, UI-independent P0.0 application identity.
//!
//! Mailbox models, safety policy, and protocol adapters begin in later milestones.

/// Working product name shown by both frontends.
pub const APP_NAME: &str = "Mailbox Toolkit";

/// A status line shared by the CLI and GUI.
pub const STARTUP_STATUS: &str = "P0.0 prototype — disconnected; no mailbox access";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_status_is_explicitly_disconnected() {
        assert!(STARTUP_STATUS.contains("disconnected"));
    }
}
