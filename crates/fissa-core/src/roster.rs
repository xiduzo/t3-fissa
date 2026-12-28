//! Who is in the party, and who may run it.
//!
//! The roster is an input to the fold, not something the fold works out. The
//! node builds it from the party's access-control group, which is where the
//! hard question lives: what a removal means when two devices disagree about
//! what came first.

use std::collections::BTreeSet;

use p2panda_core::VerifyingKey;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// Started the party. Cannot be removed.
    Owner,
    /// Named by the owner. May skip, and remove tracks.
    CoHost,
    Guest,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Roster {
    owner: VerifyingKey,
    co_hosts: BTreeSet<VerifyingKey>,
    removed: BTreeSet<VerifyingKey>,
}

impl Roster {
    #[must_use]
    pub const fn new(owner: VerifyingKey) -> Self {
        Self {
            owner,
            co_hosts: BTreeSet::new(),
            removed: BTreeSet::new(),
        }
    }

    #[must_use]
    pub fn with_co_host(mut self, member: VerifyingKey) -> Self {
        self.co_hosts.insert(member);
        self
    }

    /// Removes a member. Nothing they wrote counts any more.
    #[must_use]
    pub fn without(mut self, member: VerifyingKey) -> Self {
        self.removed.insert(member);
        self
    }

    /// A member's role, or `None` once they have been removed.
    #[must_use]
    pub fn role(&self, member: &VerifyingKey) -> Option<Role> {
        if *member == self.owner {
            Some(Role::Owner)
        } else if self.removed.contains(member) {
            None
        } else if self.co_hosts.contains(member) {
            Some(Role::CoHost)
        } else {
            Some(Role::Guest)
        }
    }

    #[must_use]
    pub fn is_host(&self, member: &VerifyingKey) -> bool {
        matches!(self.role(member), Some(Role::Owner | Role::CoHost))
    }
}
