// SPDX-License-Identifier: MPL-2.0
//! Structured errors with no raw server text or credential material.

use crate::model::Protocol;
use std::fmt;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProtocolError {
    Disconnected,
    Timeout,
    TlsValidationFailed,
    AuthenticationRejected,
    MalformedResponse,
    Rejected,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CoreError {
    InvalidIdentity(&'static str),
    InvalidAccount(&'static str),
    InvalidPath(&'static str),
    InvalidState(&'static str),
    CapabilityMismatch(&'static str),
    CapabilityUnavailable(&'static str),
    ReadOnlyViolation(&'static str),
    Protocol {
        protocol: Protocol,
        operation: &'static str,
        source: ProtocolError,
    },
}

impl fmt::Display for ProtocolError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{self:?}")
    }
}

impl std::error::Error for ProtocolError {}

impl fmt::Display for CoreError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidIdentity(field) => write!(formatter, "invalid {field} identity"),
            Self::InvalidAccount(field) => write!(formatter, "invalid account {field}"),
            Self::InvalidPath(reason) => {
                write!(formatter, "invalid application data path: {reason}")
            }
            Self::InvalidState(operation) => {
                write!(formatter, "session cannot {operation} in its current state")
            }
            Self::CapabilityMismatch(name) => {
                write!(formatter, "{name} is not a capability of this protocol")
            }
            Self::CapabilityUnavailable(name) => {
                write!(formatter, "{name} is not verified available")
            }
            Self::ReadOnlyViolation(operation) => {
                write!(formatter, "read-only policy rejects {operation}")
            }
            Self::Protocol {
                protocol,
                operation,
                source,
            } => {
                write!(formatter, "{protocol:?} {operation} failed: {source}")
            }
        }
    }
}

impl std::error::Error for CoreError {}
