// SPDX-License-Identifier: MPL-2.0
//! Authentication boundaries only; no login or OAuth flow exists in P0.1.

use crate::{error::CoreError, model::AccountId};
use std::fmt;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AuthMethod {
    Password,
    AppPassword,
    OAuth2,
}

/// Secret bytes stay separate from account configuration and are redacted in Debug.
pub struct Secret(Vec<u8>);

impl Secret {
    pub fn new(bytes: Vec<u8>) -> Result<Self, CoreError> {
        if bytes.is_empty() {
            return Err(CoreError::InvalidAccount("credential"));
        }
        Ok(Self(bytes))
    }

    /// Future protocol adapters may borrow the bytes briefly without copying them.
    pub fn expose(&self) -> &[u8] {
        &self.0
    }
}

impl Drop for Secret {
    fn drop(&mut self) {
        self.0.fill(0);
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Secret([redacted])")
    }
}

pub struct Credential {
    pub method: AuthMethod,
    pub secret: Secret,
}

impl fmt::Debug for Credential {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Credential")
            .field("method", &self.method)
            .field("secret", &self.secret)
            .finish()
    }
}

/// A future UI or approved secret provider supplies a credential on demand.
pub trait CredentialSource {
    fn acquire(&mut self, account: AccountId) -> Result<Credential, CoreError>;
}
