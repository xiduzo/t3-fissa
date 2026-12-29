//! What points buy.
//!
//! A member asks with a `Spend` that names a [`Purchase`]. The **player**
//! answers with a `SpendSettled`, and the first answer stands: only one
//! device can judge whether the points were there and the purchase made
//! sense at that moment. The fold then applies what was accepted, to the
//! track and round the purchase names.
//!
//! - **Boost** adds [`BOOST`] to the track's score. It moves the track up
//!   and keeps it from being voted out, but pays its owner nothing: a member
//!   cannot buy points with points.
//! - **Cut the line** puts the track ahead of everything that was not cut in
//!   before it. A member can do it once an hour, counted on the player's
//!   clock from its last yes.
//! - **Duel** asks the player for a duel between the track and the one after
//!   it (see [`crate::duel`]). The player says no when the playing track has
//!   too little left to hold one, so the points are not lost to bad timing.
//! - **Extra spot** raises the member's spot limit by one, for an hour from
//!   the spend, by their own clock.
//! - **Shield** keeps the track from being voted out for [`SHIELD_FOR`] from
//!   the player's answer. Only for the three members with the most points.
//!   The host can still skip it.
//!
//! Nothing can be bought for a track the player lined up: it plays next as
//! it is, so the points would buy nothing.
//!
//! Nothing is refunded: a boost on a track that is then taken back is spent.
//!
//! The player judges with [`Party::may_buy`] and its own clock. The fold does
//! not judge again: what a player accepted counts, as with every record a
//! player writes.

use std::collections::BTreeMap;

use p2panda_core::{Hash, VerifyingKey};

use crate::duel::{DUEL_MARGIN, DUEL_WINDOW};
use crate::op::{Action, Op, Purchase, TrackId};
use crate::party::{Party, HOUR};

/// What a boost adds to a track's score.
pub const BOOST: i64 = 3;

/// How long a shield lasts, in microseconds.
pub const SHIELD_FOR: u64 = 30 * 60 * 1_000_000;

/// How many members, counted from the most points down, may buy a shield.
pub const SHIELD_FOR_TOP: usize = 3;

impl Purchase {
    /// What it costs, in points.
    #[must_use]
    pub const fn price(&self) -> i64 {
        match self {
            Self::Boost { .. } => 10,
            Self::CutTheLine { .. } => 40,
            Self::Duel { .. } => 25,
            Self::ExtraSpot => 15,
            Self::Shield { .. } => 20,
        }
    }

    /// The track it is about, and the round.
    #[must_use]
    pub const fn track(&self) -> Option<(&TrackId, u32)> {
        match self {
            Self::Boost { track, round }
            | Self::CutTheLine { track, round }
            | Self::Duel { track, round }
            | Self::Shield { track, round } => Some((track, *round)),
            Self::ExtraSpot => None,
        }
    }
}

/// Why a purchase is not possible.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    NotEnoughPoints,
    /// The track does not wait in the round the purchase names.
    NotWaiting,
    /// The track is someone else's.
    NotYours,
    /// The member cut the line less than an hour ago. `again_at` is when
    /// they may again, in microseconds on the player's clock.
    CutUsed {
        again_at: u64,
    },
    /// A shield is for the members with the most points.
    NotTopThree,
    /// The rules set no spot limit, so there is no spot to buy.
    NoSpotLimit,
    /// The rules switch duels off.
    DuelsOff,
    /// The track is the last in the queue: there is nothing to duel.
    NothingAfter,
    /// A duel for this track is already asked for or running.
    AlreadyCalled,
    /// Nothing plays, or what plays has too little left to hold a duel.
    TooLate,
    /// The player lined the track up: it plays next as it is.
    LinedUp,
}

impl Refusal {
    /// A stable name for the app to switch on.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::NotEnoughPoints => "not-enough-points",
            Self::NotWaiting => "not-queued",
            Self::NotYours => "not-your-track",
            Self::CutUsed { .. } => "cut-used",
            Self::NotTopThree => "not-top-three",
            Self::NoSpotLimit => "no-spot-limit",
            Self::DuelsOff => "duels-off",
            Self::NothingAfter => "nothing-after",
            Self::AlreadyCalled => "duel-already-called",
            Self::TooLate => "duel-too-late",
            Self::LinedUp => "lined-up",
        }
    }
}

/// A spend the player has not answered yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unsettled {
    /// Id of the `Spend` operation.
    pub id: Hash,
    pub by: VerifyingKey,
    pub buys: Purchase,
    /// The spender's clock when they asked, in microseconds.
    pub at: u64,
}

/// A spend the player accepted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spent {
    /// Id of the `Spend` operation.
    pub id: Hash,
    pub by: VerifyingKey,
    pub buys: Purchase,
    /// The spender's clock when they asked, in microseconds.
    pub spent_at: u64,
    /// The player's clock when it said yes, in microseconds.
    pub settled_at: u64,
}

impl Party {
    /// Whether a member may buy something at `now`, in microseconds on the
    /// clock of whoever asks. The player asks this before it answers a
    /// spend; the app asks it before it offers one.
    ///
    /// # Errors
    ///
    /// The reason it is not possible.
    pub fn may_buy(&self, member: &VerifyingKey, buys: &Purchase, now: u64) -> Result<(), Refusal> {
        if let Some((track, round)) = buys.track() {
            let queued = self
                .queue
                .iter()
                .find(|queued| queued.track == *track && self.round(track) == round)
                .ok_or(Refusal::NotWaiting)?;
            if queued.added_by != *member {
                return Err(Refusal::NotYours);
            }
            // It plays next whatever is bought for it.
            if queued.lined_up {
                return Err(Refusal::LinedUp);
            }
        }
        match buys {
            Purchase::Boost { .. } => {}
            Purchase::CutTheLine { .. } => {
                let since = now.saturating_sub(HOUR);
                let last = self
                    .spent
                    .iter()
                    .filter(|spent| spent.by == *member && spent.settled_at > since)
                    .filter(|spent| matches!(spent.buys, Purchase::CutTheLine { .. }))
                    .map(|spent| spent.settled_at)
                    .max();
                if let Some(last) = last {
                    return Err(Refusal::CutUsed {
                        again_at: last.saturating_add(HOUR),
                    });
                }
            }
            Purchase::Duel { track, .. } => self.may_call_a_duel(track, now)?,
            Purchase::ExtraSpot => {
                if self.rules.spots_per_hour == 0 {
                    return Err(Refusal::NoSpotLimit);
                }
            }
            Purchase::Shield { .. } => {
                let mine = self.balance(member);
                let ahead = self
                    .members
                    .iter()
                    .filter(|other| other.key != *member && self.balance(&other.key) > mine)
                    .count();
                if ahead >= SHIELD_FOR_TOP {
                    return Err(Refusal::NotTopThree);
                }
            }
        }
        if self.balance(member) < buys.price() {
            return Err(Refusal::NotEnoughPoints);
        }
        Ok(())
    }

    fn may_call_a_duel(&self, track: &TrackId, now: u64) -> Result<(), Refusal> {
        if self.rules.duel_every.is_none() {
            return Err(Refusal::DuelsOff);
        }
        let position = self.queue.iter().position(|queued| queued.track == *track);
        let in_a_duel = self
            .open_duel()
            .is_some_and(|duel| duel.a == *track || duel.b == *track);
        let called = position.is_some_and(|at| self.queue[at].duel_called);
        if in_a_duel || called {
            return Err(Refusal::AlreadyCalled);
        }
        if position.is_none_or(|at| at + 1 >= self.queue.len()) {
            return Err(Refusal::NothingAfter);
        }
        let in_time = self.now_playing().is_some_and(|play| {
            !play.skipped && play.ends_at() >= now.saturating_add(DUEL_WINDOW + DUEL_MARGIN)
        });
        if !in_time {
            return Err(Refusal::TooLate);
        }
        Ok(())
    }
}

/// Spends by what the players said: the accepted ones, in the order they
/// were accepted, and the ones still waiting for an answer, oldest first.
pub(crate) fn settled(
    ops: &BTreeMap<Hash, &Op>,
    holders: &BTreeMap<u64, VerifyingKey>,
) -> (Vec<Spent>, Vec<Unsettled>) {
    let mut answers: Vec<(u64, u64, Hash, Hash, bool, u64)> = ops
        .values()
        .filter_map(|op| match op.action {
            Action::SpendSettled {
                spend,
                term,
                accepted,
            } if holders.get(&term) == Some(&op.author) => {
                Some((term, op.seq, op.id, spend, accepted, op.timestamp))
            }
            _ => None,
        })
        .collect();
    answers.sort_unstable();

    let mut answered: BTreeMap<Hash, bool> = BTreeMap::new();
    let mut spent = Vec::new();
    for (_, _, _, spend, accepted, settled_at) in answers {
        if answered.contains_key(&spend) {
            continue;
        }
        answered.insert(spend, accepted);
        let Some(asked) = ops.get(&spend) else {
            continue;
        };
        if let (true, Action::Spend { buys }) = (accepted, &asked.action) {
            spent.push(Spent {
                id: spend,
                by: asked.author,
                buys: buys.clone(),
                spent_at: asked.timestamp,
                settled_at,
            });
        }
    }

    let mut waiting: Vec<(u64, Hash, &Op)> = ops
        .values()
        .filter(|op| matches!(op.action, Action::Spend { .. }) && !answered.contains_key(&op.id))
        .map(|op| (op.timestamp, op.id, *op))
        .collect();
    waiting.sort_unstable_by_key(|(at, id, _)| (*at, *id));
    let unsettled = waiting
        .into_iter()
        .filter_map(|(at, id, op)| match &op.action {
            Action::Spend { buys } => Some(Unsettled {
                id,
                by: op.author,
                buys: buys.clone(),
                at,
            }),
            _ => None,
        })
        .collect();
    (spent, unsettled)
}

#[cfg(test)]
mod tests;
