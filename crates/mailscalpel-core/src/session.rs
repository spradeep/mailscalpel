// SPDX-License-Identifier: MPL-2.0
//! Session lifecycle and the only path from a remote request to an adapter.

use crate::{
    capability::Capability,
    error::CoreError,
    model::{AccountConfig, Protocol},
    paths::ResolvedPaths,
    policy::{ReadOnlyPolicy, ReadOperation, RemoteOperation},
    source::{MailboxSource, ReadResponse},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SessionState {
    Disconnected,
    Ready,
    Closed,
}

pub struct Session {
    account: AccountConfig,
    paths: ResolvedPaths,
    policy: ReadOnlyPolicy,
    state: SessionState,
}

impl Session {
    pub fn new(account: AccountConfig, paths: ResolvedPaths) -> Self {
        Self {
            account,
            paths,
            policy: ReadOnlyPolicy,
            state: SessionState::Disconnected,
        }
    }

    pub const fn state(&self) -> SessionState {
        self.state
    }
    pub fn paths(&self) -> &ResolvedPaths {
        &self.paths
    }

    /// Marks a supplied adapter ready; P0.1 supplies mock adapters only.
    pub fn begin(&mut self, source: &impl MailboxSource) -> Result<(), CoreError> {
        if self.state != SessionState::Disconnected {
            return Err(CoreError::InvalidState("begin"));
        }
        if source.account() != self.account.id()
            || source.protocol() != self.account.protocol()
            || source.capabilities().protocol() != source.protocol()
        {
            return Err(CoreError::InvalidAccount("adapter identity"));
        }
        self.state = SessionState::Ready;
        Ok(())
    }

    pub fn perform(
        &self,
        source: &mut impl MailboxSource,
        operation: RemoteOperation,
    ) -> Result<ReadResponse, CoreError> {
        self.policy.authorize(&operation)?;
        if self.state != SessionState::Ready {
            return Err(CoreError::InvalidState("perform a read"));
        }
        if source.account() != self.account.id()
            || source.protocol() != self.account.protocol()
            || source.capabilities().protocol() != source.protocol()
        {
            return Err(CoreError::InvalidAccount("adapter identity"));
        }
        match operation {
            RemoteOperation::Read(read) => {
                if read
                    .account()
                    .is_some_and(|account| account != self.account.id())
                {
                    return Err(CoreError::InvalidIdentity("request account"));
                }
                if let ReadOperation::PreviewText(locator) = &read {
                    if locator.protocol() != self.account.protocol() {
                        return Err(CoreError::InvalidIdentity("request protocol"));
                    }
                    if self.account.protocol() == Protocol::Pop3 {
                        source
                            .capabilities()
                            .require_verified(Capability::Pop3Top)?;
                    }
                }
                source.read(read)
            }
            RemoteOperation::Mutation(mutation) => {
                Err(CoreError::ReadOnlyViolation(mutation.name()))
            }
        }
    }

    /// P0.1 owns no files: closing never removes explicit user exports.
    pub fn close(&mut self) -> Result<(), CoreError> {
        if self.state == SessionState::Closed {
            return Err(CoreError::InvalidState("close"));
        }
        self.state = SessionState::Closed;
        Ok(())
    }
}
