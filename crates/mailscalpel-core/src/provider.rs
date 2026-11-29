// SPDX-License-Identifier: MPL-2.0
//! Provider identity describes expected semantics, never server capability proof.

use crate::model::Protocol;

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
