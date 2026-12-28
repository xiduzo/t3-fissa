//! Who runs the party.
//!
//! One member at a time is the host. The member who started the party holds
//! host term 0. A host hands over by naming the next one, who then holds the
//! next term. Every host action names the term it is done under, and counts
//! only from the holder of that term, up to their hand-over.
//!
//! That makes what hosts did one line with no forks: term after term, and
//! within a term the order of one member's own log. No clock decides
//! anything, and two devices cannot disagree about who the host is once they
//! have the same operations.

use std::collections::BTreeMap;

use p2panda_core::{Hash, VerifyingKey};

use crate::op::{Action, HostAction, Op};

/// The member who runs the party.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Host {
    pub member: VerifyingKey,
    pub term: u64,
    /// Who handed over to them, and that member's clock when they did, in
    /// microseconds. `None` for the member who started the party.
    pub made_by: Option<(VerifyingKey, u64)>,
}

/// The host, and everything hosts did that counts, oldest first.
pub(crate) struct Hosting<'a> {
    pub(crate) host: Host,
    pub(crate) acts: Vec<(&'a Op, &'a HostAction)>,
}

pub(crate) fn hosting<'a>(owner: VerifyingKey, ops: &BTreeMap<Hash, &'a Op>) -> Hosting<'a> {
    let mut by_term: BTreeMap<u64, Vec<(&'a Op, &'a HostAction)>> = BTreeMap::new();
    for op in ops.values().copied() {
        if let Action::Host { term, does } = &op.action {
            by_term.entry(*term).or_default().push((op, does));
        }
    }

    let mut host = Host {
        member: owner,
        term: 0,
        made_by: None,
    };
    let mut acts = Vec::new();
    // Each pass moves to a higher term, and a term needs an operation to be
    // reached, so this ends.
    loop {
        let mut theirs: Vec<(&Op, &HostAction)> = by_term
            .remove(&host.term)
            .unwrap_or_default()
            .into_iter()
            .filter(|(op, _)| op.author == host.member)
            .collect();
        theirs.sort_unstable_by_key(|(op, _)| (op.seq, op.id));

        let mut next = None;
        for (op, does) in theirs {
            acts.push((op, does));
            if let HostAction::HandOver { to } = does {
                next = Some(Host {
                    member: *to,
                    term: host.term.saturating_add(1),
                    made_by: Some((op.author, op.timestamp)),
                });
                break;
            }
        }
        match next {
            Some(next) if next.term > host.term => host = next,
            _ => break,
        }
    }
    Hosting { host, acts }
}
