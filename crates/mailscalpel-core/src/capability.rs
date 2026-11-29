// SPDX-License-Identifier: MPL-2.0
//! Protocol-specific optional features. Provider names never imply support.

use crate::{error::CoreError, model::Protocol};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Support {
    #[default]
    Unknown,
    Advertised,
    Verified,
    Unsupported,
}

impl Support {
    pub const fn is_verified(self) -> bool {
        matches!(self, Self::Verified)
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ImapCapabilities {
    pub special_use: Support,
    pub gmail_extension: Support,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Pop3Capabilities {
    pub capa: Support,
    pub uidl: Support,
    pub top: Support,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Capabilities {
    Imap(ImapCapabilities),
    Pop3(Pop3Capabilities),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Capability {
    ImapSpecialUse,
    GmailExtension,
    Pop3Capa,
    Pop3Uidl,
    Pop3Top,
}

impl Capabilities {
    pub const fn protocol(self) -> Protocol {
        match self {
            Self::Imap(_) => Protocol::Imap,
            Self::Pop3(_) => Protocol::Pop3,
        }
    }

    pub fn support(self, capability: Capability) -> Result<Support, CoreError> {
        match (self, capability) {
            (Self::Imap(caps), Capability::ImapSpecialUse) => Ok(caps.special_use),
            (Self::Imap(caps), Capability::GmailExtension) => Ok(caps.gmail_extension),
            (Self::Pop3(caps), Capability::Pop3Capa) => Ok(caps.capa),
            (Self::Pop3(caps), Capability::Pop3Uidl) => Ok(caps.uidl),
            (Self::Pop3(caps), Capability::Pop3Top) => Ok(caps.top),
            _ => Err(CoreError::CapabilityMismatch("requested feature")),
        }
    }

    pub fn require_verified(self, capability: Capability) -> Result<(), CoreError> {
        if self.support(capability)?.is_verified() {
            Ok(())
        } else {
            Err(CoreError::CapabilityUnavailable("requested feature"))
        }
    }
}
