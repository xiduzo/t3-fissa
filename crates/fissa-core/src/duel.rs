//! Duels: two waiting tracks, a few seconds, one pick each.
//!
//! The **player** runs a duel, because a duel needs one clock and one count:
//!
//! - **When.** A duel is due after every `Rules::duel_every` plays, and
//!   whenever a member bought one (see [`crate::spend`]). A bought duel whose
//!   track left the queue lapses without a refund. The player opens a duel
//!   while the playing track has between [`DUEL_LEAD`] and
//!   [`DUEL_WINDOW`] + [`DUEL_MARGIN`] left, so it is decided before the next
//!   track has to start. One duel is open at a time, and none while the host
//!   is ending the party.
//! - **Who.** A duel by the rules is between the first two tracks in the
//!   queue that did not cut the line and that the player did not line up. A
//!   duel a member bought is between their track and the one after it. `a` is
//!   the one that was ahead. None opens while a track is lined up.
//! - **Votes.** One pick per member; the latest in their own log counts. A
//!   pick for a track that is not in the duel counts for nothing.
//! - **The end.** At `closes_at`, on its own clock, the player counts the
//!   picks it has and writes the result. That result stands: a pick that
//!   reaches the player later does not change it. The track with more picks
//!   wins. A tie has no winner, and neither has a duel in which a track left
//!   the queue meanwhile. A skip by the host closes a duel at once. So does a
//!   player whose app may be stopped soon, because the tracks it hands over
//!   wait for the result, and a new player with a duel the last one left
//!   open: it cannot go by another device's clock.
//! - **The prize.** The winner goes to the front of the queue, behind only
//!   the tracks that cut the line. The loser keeps its place and its score.
//!   Nobody earns or loses points.
//! - **Protection.** A track is not voted out while it is in an open duel.
//! - **Streak.** How many duels in a row a member picked the winner of,
//!   counted back from the latest. A duel they sat out, or that had no
//!   winner, is passed over. A late pick still counts here: the streak is
//!   the member's own bragging right, and it does not move the queue.

use std::collections::BTreeMap;

use p2panda_core::{Hash, VerifyingKey};

use crate::op::{Action, Op, Purchase, TrackId};
use crate::party::{Party, Pinned};
use crate::spend::Spent;

/// How long a duel takes votes, in microseconds.
pub const DUEL_WINDOW: u64 = 10_000_000;

/// The player opens a duel that is due once the playing track has this much
/// left or less, in microseconds.
pub const DUEL_LEAD: u64 = 25_000_000;

/// A duel has to close this long before the playing track ends, in
/// microseconds. With less left, it waits for the next track.
pub const DUEL_MARGIN: u64 = 2_000_000;

/// How a duel went, as the player counted it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DuelResult {
    /// `None` for a tie, or when a track left the queue meanwhile.
    pub winner: Option<TrackId>,
    pub a_votes: u32,
    pub b_votes: u32,
    /// The player's clock when it closed, in microseconds.
    pub closed_at: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Duel {
    /// Id of the `DuelOpened` operation.
    pub id: Hash,
    /// The player term it was opened in.
    pub term: u64,
    /// The track that was ahead in the queue.
    pub a: TrackId,
    pub b: TrackId,
    /// The player's clock when it opened and when it closes, in
    /// microseconds.
    pub opened_at: u64,
    pub closes_at: u64,
    /// The member who bought the duel, if one did.
    pub called_by: Option<VerifyingKey>,
    /// Each member's pick, late ones included.
    pub picks: BTreeMap<VerifyingKey, TrackId>,
    /// `None` while the duel is open.
    pub result: Option<DuelResult>,
    /// The round the winner is in front of the queue for, if there is one.
    pub(crate) prize: Option<u32>,
}

impl Duel {
    /// The picks so far, for `a` and for `b`.
    #[must_use]
    pub fn votes(&self) -> (u32, u32) {
        let count = |track: &TrackId| {
            let picks = self.picks.values().filter(|pick| *pick == track).count();
            u32::try_from(picks).unwrap_or(u32::MAX)
        };
        (count(&self.a), count(&self.b))
    }
}

/// A duel a member bought that the player has not opened yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Call {
    /// Id of the `Spend` operation.
    pub spend: Hash,
    pub by: VerifyingKey,
    pub track: TrackId,
}

/// When the next duel happens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Due {
    /// How many more tracks start before it: 0 is at the end of the track
    /// that plays now.
    pub after_tracks: u32,
    /// The member who bought it, if one did.
    pub called_by: Option<VerifyingKey>,
}

/// A `DuelOpened` that counts, with the round each track was in.
pub(crate) struct Opened<'a> {
    pub(crate) op: &'a Op,
    pub(crate) rounds: (u32, u32),
}

/// The `DuelClosed` that stands for a duel.
pub(crate) struct Closed<'a> {
    pub(crate) op: &'a Op,
    /// The winner's round, if it is the round the track was in when the duel
    /// opened: otherwise the track played or was dropped meanwhile.
    pub(crate) prize: Option<u32>,
}

/// Every duel, in the order the players opened them.
pub(crate) fn duels(
    opened: &[Opened],
    closed: &BTreeMap<Hash, Closed>,
    ops: &BTreeMap<Hash, &Op>,
) -> Vec<Duel> {
    // Each member's latest pick, by duel.
    let mut picks: BTreeMap<Hash, BTreeMap<VerifyingKey, (&Op, &TrackId)>> = BTreeMap::new();
    for op in ops.values().copied() {
        if let Action::DuelVote { duel, pick } = &op.action {
            let of_duel = picks.entry(*duel).or_default();
            let newer = of_duel
                .get(&op.author)
                .is_none_or(|(latest, _)| (op.seq, op.id) > (latest.seq, latest.id));
            if newer {
                of_duel.insert(op.author, (op, pick));
            }
        }
    }

    opened
        .iter()
        .filter_map(|opened| {
            let Action::DuelOpened {
                term,
                a,
                b,
                closes_at,
                call,
            } = &opened.op.action
            else {
                return None;
            };
            let called_by = call
                .and_then(|call| ops.get(&call))
                .filter(|asked| {
                    matches!(
                        asked.action,
                        Action::Spend {
                            buys: Purchase::Duel { .. }
                        }
                    )
                })
                .map(|asked| asked.author);
            let picks = picks
                .get(&opened.op.id)
                .into_iter()
                .flatten()
                .filter(|(_, (_, pick))| *pick == a || *pick == b)
                .map(|(member, (_, pick))| (*member, (*pick).clone()))
                .collect();
            let closed = closed.get(&opened.op.id);
            let result = closed.and_then(|closed| match &closed.op.action {
                Action::DuelClosed {
                    winner,
                    a_votes,
                    b_votes,
                    ..
                } => Some(DuelResult {
                    winner: winner.clone().filter(|winner| winner == a || winner == b),
                    a_votes: *a_votes,
                    b_votes: *b_votes,
                    closed_at: closed.op.timestamp,
                }),
                _ => None,
            });
            Some(Duel {
                id: opened.op.id,
                term: *term,
                a: a.clone(),
                b: b.clone(),
                opened_at: opened.op.timestamp,
                closes_at: *closes_at,
                called_by,
                picks,
                result,
                prize: closed.and_then(|closed| closed.prize),
            })
        })
        .collect()
}

/// The duels members bought that no player has opened, oldest first. A
/// call lapses when its track stops waiting in the round it was bought for.
pub(crate) fn calls(
    spent: &[Spent],
    opened: &[Opened],
    still_waits: impl Fn(&TrackId, u32) -> bool,
) -> Vec<Call> {
    spent
        .iter()
        .filter_map(|spent| {
            let Purchase::Duel { track, round } = &spent.buys else {
                return None;
            };
            if !still_waits(track, *round) {
                return None;
            }
            let answered = opened.iter().any(|opened| {
                matches!(opened.op.action, Action::DuelOpened { call, .. } if call == Some(spent.id))
            });
            (!answered).then(|| Call {
                spend: spent.id,
                by: spent.by,
                track: track.clone(),
            })
        })
        .collect()
}

impl Party {
    /// The duel that is taking votes, if one is.
    #[must_use]
    pub fn open_duel(&self) -> Option<&Duel> {
        self.duels.iter().rev().find(|duel| duel.result.is_none())
    }

    /// The latest duel that was closed.
    #[must_use]
    pub fn last_duel(&self) -> Option<&Duel> {
        self.duels.iter().rev().find(|duel| duel.result.is_some())
    }

    /// The duel the player should open now if the time is right: the two
    /// tracks, the one ahead first, and the spend that asked for it.
    #[must_use]
    pub fn next_duel(&self) -> Option<(TrackId, TrackId, Option<Hash>)> {
        if self.open_duel().is_some() || self.ending.is_some() {
            return None;
        }
        let called = self.calls.iter().find_map(|call| {
            let at = self
                .queue
                .iter()
                .position(|queued| queued.track == call.track && !queued.lined_up)?;
            let after = self.queue.get(at + 1)?;
            Some((call.track.clone(), after.track.clone(), Some(call.spend)))
        });
        called.or_else(|| {
            let every = self.rules.duel_every.filter(|every| *every > 0)?;
            if self.plays_since_duel < every {
                return None;
            }
            let (a, b) = self.contenders()?;
            Some((a.clone(), b.clone(), None))
        })
    }

    /// The two tracks a duel by the rules would be between now: the first
    /// two in the queue that did not cut the line and are not lined up.
    fn contenders(&self) -> Option<(&TrackId, &TrackId)> {
        let mut open = self
            .queue
            .iter()
            .filter(|queued| queued.pinned != Some(Pinned::CutTheLine) && !queued.lined_up);
        Some((&open.next()?.track, &open.next()?.track))
    }

    /// When the next duel happens, for the screen that announces it. `None`
    /// while one is open, when duels are off, while the party is ending, and
    /// while fewer than two tracks wait that a duel could be between.
    #[must_use]
    pub fn duel_due(&self) -> Option<Due> {
        if self.open_duel().is_some() || self.ending.is_some() {
            return None;
        }
        // No duel opens before the speaker is through what it holds.
        let held = u32::try_from(self.lined_up.len()).unwrap_or(u32::MAX);
        let fixed = |track: &TrackId| self.lined_up.iter().any(|next| next.track == *track);
        if let Some(call) = self.calls.iter().find(|call| !fixed(&call.track)) {
            return Some(Due {
                after_tracks: held,
                called_by: Some(call.by),
            });
        }
        let every = self.rules.duel_every.filter(|every| *every > 0)?;
        self.contenders()?;
        Some(Due {
            after_tracks: every.saturating_sub(self.plays_since_duel).max(held),
            called_by: None,
        })
    }

    /// How many duels in a row a member picked the winner of.
    #[must_use]
    pub fn streak(&self, member: &VerifyingKey) -> u32 {
        let mut streak = 0;
        for duel in self.duels.iter().rev() {
            let winner = duel
                .result
                .as_ref()
                .and_then(|result| result.winner.as_ref());
            match (winner, duel.picks.get(member)) {
                (Some(winner), Some(pick)) if pick == winner => streak += 1,
                (Some(_), Some(_)) => break,
                _ => {}
            }
        }
        streak
    }
}

#[cfg(test)]
mod tests;
