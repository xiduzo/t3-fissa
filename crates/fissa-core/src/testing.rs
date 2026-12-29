//! Test members and their logs.

use std::cell::Cell;
use std::sync::atomic::{AtomicU64, Ordering};

use p2panda_core::{Hash, SigningKey, VerifyingKey};

use crate::op::{Action, HostAction, Op, Purchase, TrackId, TrackInfo, Vote};

/// One clock for every test member, so a later operation has a later time.
static CLOCK: AtomicU64 = AtomicU64::new(1);

/// A member and their log.
pub(crate) struct Member {
    pub(crate) key: VerifyingKey,
    seq: Cell<u64>,
}

impl Member {
    pub(crate) fn new() -> Self {
        Self {
            key: SigningKey::generate().verifying_key(),
            seq: Cell::new(0),
        }
    }

    fn op(&self, action: Action) -> Op {
        self.op_at(CLOCK.fetch_add(1, Ordering::Relaxed), action)
    }

    /// An operation with a chosen time, for tests about time.
    pub(crate) fn op_at(&self, timestamp: u64, action: Action) -> Op {
        let seq = self.seq.get();
        self.seq.set(seq + 1);
        Op {
            id: Hash::digest(format!("{}/{seq}", self.key.to_hex())),
            author: self.key,
            seq,
            timestamp,
            action,
        }
    }

    pub(crate) fn add(&self, id: &str) -> Op {
        self.add_for(id, 0)
    }

    pub(crate) fn add_for(&self, id: &str, round: u32) -> Op {
        self.op(Action::AddTrack {
            track: track(id),
            round,
            info: info(id),
        })
    }

    pub(crate) fn vote(&self, id: &str, round: u32, vote: Vote) -> Op {
        self.op(Action::Vote {
            track: track(id),
            round,
            vote,
        })
    }

    pub(crate) fn up(&self, id: &str) -> Op {
        self.vote(id, 0, Vote::Up)
    }

    pub(crate) fn claim(&self, term: u64) -> Op {
        self.op(Action::ClaimPlayer { term })
    }

    pub(crate) fn started(&self, id: &str, term: u64) -> Op {
        self.op(Action::TrackStarted {
            track: track(id),
            term,
            duration_ms: 180_000,
            progress_ms: 0,
        })
    }

    /// Lines a three-minute track up to follow the one that plays.
    pub(crate) fn lined_up(&self, id: &str, term: u64) -> Op {
        self.op(Action::TrackLinedUp {
            track: track(id),
            term,
            duration_ms: 180_000,
        })
    }

    /// Does something as the host of a term.
    pub(crate) fn host(&self, term: u64, does: HostAction) -> Op {
        self.op(Action::Host { term, does })
    }

    /// Skips a play as the member who started the party.
    pub(crate) fn skip(&self, play: &Op) -> Op {
        self.host(0, HostAction::Skip { play: play.id })
    }

    pub(crate) fn hello(&self, name: &str) -> Op {
        self.op(Action::Hello {
            name: name.to_owned(),
            image: None,
        })
    }

    pub(crate) fn leave(&self, keep_tracks: bool) -> Op {
        self.op(Action::Leave { keep_tracks })
    }

    pub(crate) fn dropped(&self, id: &str, term: u64) -> Op {
        self.op(Action::TrackDropped {
            track: track(id),
            term,
        })
    }

    pub(crate) fn take_back(&self, add: &Op) -> Op {
        self.op(Action::RemoveTrack { add: add.id })
    }

    pub(crate) fn spend(&self, buys: Purchase) -> Op {
        self.op(Action::Spend { buys })
    }

    /// Opens a duel that closes at a chosen time.
    pub(crate) fn duel(&self, a: &str, b: &str, term: u64, closes_at: u64) -> Op {
        self.op(Action::DuelOpened {
            term,
            a: track(a),
            b: track(b),
            closes_at,
            call: None,
        })
    }

    pub(crate) fn pick(&self, duel: &Op, id: &str) -> Op {
        self.op(Action::DuelVote {
            duel: duel.id,
            pick: track(id),
        })
    }

    /// Closes a duel with the result a player would have counted.
    pub(crate) fn close(
        &self,
        duel: &Op,
        term: u64,
        winner: Option<&str>,
        votes: (u32, u32),
    ) -> Op {
        self.op(Action::DuelClosed {
            term,
            duel: duel.id,
            winner: winner.map(track),
            a_votes: votes.0,
            b_votes: votes.1,
        })
    }

    pub(crate) fn settle(&self, spend: &Op, term: u64, accepted: bool) -> Op {
        self.op(Action::SpendSettled {
            spend: spend.id,
            term,
            accepted,
        })
    }
}

pub(crate) fn track(id: &str) -> TrackId {
    TrackId(id.to_owned())
}

/// Track info for a test track: its id as its name.
pub(crate) fn info(id: &str) -> TrackInfo {
    TrackInfo {
        name: id.to_owned(),
        artists: vec!["Someone".to_owned()],
        image: None,
        duration_ms: 180_000,
        explicit: false,
    }
}
