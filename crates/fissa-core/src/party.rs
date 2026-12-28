//! The party: one state from everyone's operations.
//!
//! Every rule here is chosen so that the result does not depend on the order
//! operations arrive in:
//!
//! - **Members.** Operations from a member the roster has removed are not
//!   heard. An operation seen twice counts once.
//! - **Player.** The claim with the lowest id holds its term. The holder of
//!   the highest term is the player.
//! - **Plays.** A `TrackStarted` counts only from the holder of its term.
//!   Plays are ordered by term, then by position in the player's log. The
//!   last one is what is playing now.
//! - **Tracks.** A track belongs to whoever added it first, among the adds
//!   that were not taken back.
//! - **Queue.** A track waits in its current round if it was added for that
//!   round or holds a vote from it. Highest score first, then longest
//!   waiting. The track that is playing does not wait.
//! - **Points.** Everyone starts with 50. A track's owner earns each vote
//!   others cast on it, earns its score again when it plays, and loses 5 when
//!   a host skips it. A member's vote on their own track earns them nothing.
//!   A spend costs points only once the player accepts it.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use p2panda_core::{Hash, VerifyingKey};

use crate::op::{Action, Op, TrackId, TrackInfo, Vote};
use crate::roster::Roster;

/// What every member starts with.
pub const STARTING_BALANCE: i64 = 50;

/// What a track's owner loses when a host skips it.
pub const SKIP_PENALTY: i64 = -5;

/// The member whose Spotify account plays the music.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Player {
    pub member: VerifyingKey,
    pub term: u64,
    /// The member's clock when they claimed the term, in microseconds.
    pub claimed_at: u64,
}

/// A spend the player has not answered yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unsettled {
    /// Id of the `Spend` operation.
    pub id: Hash,
    pub by: VerifyingKey,
    pub amount: u32,
}

/// A track the player started.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Play {
    /// Id of the `TrackStarted` operation.
    pub id: Hash,
    pub track: TrackId,
    pub by: VerifyingKey,
    pub term: u64,
    /// The player's clock when it started, in microseconds.
    pub started_at: u64,
    pub duration_ms: u32,
    pub skipped: bool,
}

/// A track waiting to be played.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Queued {
    pub track: TrackId,
    pub added_by: VerifyingKey,
    pub score: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Party {
    pub player: Option<Player>,
    /// Everything that played, oldest first.
    pub plays: Vec<Play>,
    /// What plays next, first to last.
    pub queue: Vec<Queued>,
    /// Spends waiting for the player's answer, oldest first.
    pub unsettled: Vec<Unsettled>,
    rounds: BTreeMap<TrackId, u32>,
    info: BTreeMap<TrackId, TrackInfo>,
    /// Each member's standing vote on a track in its current round.
    standing: BTreeMap<(TrackId, VerifyingKey), Vote>,
    earned: BTreeMap<VerifyingKey, i64>,
}

/// A member's latest vote on one track in one round.
type Cast<'a> = BTreeMap<VerifyingKey, (&'a Op, Vote)>;

impl Party {
    /// The last track the player started. Whether it is still playing is for
    /// the caller to judge from `started_at` and `duration_ms`.
    #[must_use]
    pub fn now_playing(&self) -> Option<&Play> {
        self.plays.last()
    }

    /// The round a track is in: how often it has played. A new add or vote
    /// has to name this round to count.
    #[must_use]
    pub fn round(&self, track: &TrackId) -> u32 {
        self.rounds.get(track).copied().unwrap_or_default()
    }

    /// How to show a track, as its owner added it. `None` for a track nobody
    /// has added.
    #[must_use]
    pub fn info(&self, track: &TrackId) -> Option<&TrackInfo> {
        self.info.get(track)
    }

    /// A member's vote on a track in its current round, if they have one.
    #[must_use]
    pub fn vote(&self, member: &VerifyingKey, track: &TrackId) -> Option<Vote> {
        self.standing.get(&(track.clone(), *member)).copied()
    }

    /// A member's points.
    #[must_use]
    pub fn balance(&self, member: &VerifyingKey) -> i64 {
        STARTING_BALANCE + self.earned.get(member).copied().unwrap_or_default()
    }

    /// Builds the party from every operation known so far.
    #[must_use]
    pub fn fold<'a>(roster: &Roster, ops: impl IntoIterator<Item = &'a Op>) -> Self {
        let ops: BTreeMap<Hash, &'a Op> = ops
            .into_iter()
            .filter(|op| roster.role(&op.author).is_some())
            .map(|op| (op.id, op))
            .collect();

        let holders = holders(&ops);
        let adds = live_adds(&ops, roster);
        let votes = latest_votes(&ops);
        // A track belongs to its earliest add, which also says how it is shown.
        let first_adds: BTreeMap<&TrackId, &Op> = adds
            .iter()
            .filter_map(|(track, adds)| {
                let first = adds.iter().min_by_key(|(op, _)| (op.timestamp, op.id))?;
                Some((*track, first.0))
            })
            .collect();
        let owners: BTreeMap<&TrackId, VerifyingKey> = first_adds
            .iter()
            .map(|(track, add)| (*track, add.author))
            .collect();
        let info = first_adds
            .iter()
            .filter_map(|(track, add)| match &add.action {
                Action::AddTrack { info, .. } => Some(((*track).clone(), info.clone())),
                _ => None,
            })
            .collect();
        let skipped: BTreeSet<Hash> = ops
            .values()
            .filter_map(|op| match op.action {
                Action::Skip { play } if roster.is_host(&op.author) => Some(play),
                _ => None,
            })
            .collect();

        let mut earned: BTreeMap<VerifyingKey, i64> = BTreeMap::new();
        let mut rounds: BTreeMap<&TrackId, u32> = BTreeMap::new();
        let mut plays = Vec::new();
        for op in started(&ops, &holders) {
            let Action::TrackStarted {
                track,
                term,
                duration_ms,
            } = &op.action
            else {
                continue;
            };
            let round = rounds.entry(track).or_default();
            let was_skipped = skipped.contains(&op.id);
            if let Some(owner) = owners.get(track) {
                let reward = tally(votes.get(&(track, *round)), Some(owner));
                let penalty = if was_skipped { SKIP_PENALTY } else { 0 };
                *earned.entry(*owner).or_default() += reward + penalty;
            }
            *round += 1;
            plays.push(Play {
                id: op.id,
                track: track.clone(),
                by: op.author,
                term: *term,
                started_at: op.timestamp,
                duration_ms: *duration_ms,
                skipped: was_skipped,
            });
        }

        // Votes received. A vote for a round the track has not reached earns
        // nothing, or one member could vote in a thousand rounds at once.
        for ((track, round), cast) in &votes {
            let reached = rounds.get(track).copied().unwrap_or_default();
            if let (true, Some(owner)) = (*round <= reached, owners.get(track)) {
                *earned.entry(*owner).or_default() += tally(Some(cast), Some(owner));
            }
        }

        let standing = standing(&votes, &rounds);

        let (accepted, unsettled) = spends(&ops, &holders);
        for (member, amount) in accepted {
            *earned.entry(member).or_default() -= amount;
        }

        let playing = plays.last().map(|play| &play.track);
        let waiting = waiting(&adds, &votes, &rounds, playing);

        let queue = waiting
            .into_iter()
            .filter_map(|(score, track)| {
                Some(Queued {
                    track: track.clone(),
                    added_by: *owners.get(track)?,
                    score,
                })
            })
            .collect();

        Self {
            player: player(&ops, &holders),
            plays,
            queue,
            unsettled,
            rounds: rounds
                .into_iter()
                .map(|(track, round)| (track.clone(), round))
                .collect(),
            info,
            standing,
            earned,
        }
    }
}

/// The tracks that wait, in play order, each with its score.
///
/// A track waits in its current round if it was added for that round or
/// holds a vote from it. The track that is playing does not wait.
fn waiting<'a>(
    adds: &BTreeMap<&'a TrackId, Vec<(&'a Op, u32)>>,
    votes: &BTreeMap<(&'a TrackId, u32), Cast<'a>>,
    rounds: &BTreeMap<&TrackId, u32>,
    playing: Option<&TrackId>,
) -> Vec<(i64, &'a TrackId)> {
    let mut waiting = Vec::new();
    for (track, track_adds) in adds {
        if playing == Some(*track) {
            continue;
        }
        let round = rounds.get(track).copied().unwrap_or_default();
        let cast = votes.get(&(*track, round));
        let add_times = track_adds
            .iter()
            .filter(|(_, for_round)| *for_round == round)
            .map(|(op, _)| op.timestamp);
        let vote_times = cast
            .into_iter()
            .flatten()
            .filter(|(_, (_, vote))| *vote != Vote::Cleared)
            .map(|(_, (op, _))| op.timestamp);
        if let Some(since) = add_times.chain(vote_times).min() {
            waiting.push((Reverse(tally(cast, None)), since, *track));
        }
    }
    waiting.sort_unstable();
    waiting
        .into_iter()
        .map(|(Reverse(score), _, track)| (score, track))
        .collect()
}

/// Each member's standing vote on a track in its current round.
fn standing(
    votes: &BTreeMap<(&TrackId, u32), Cast>,
    rounds: &BTreeMap<&TrackId, u32>,
) -> BTreeMap<(TrackId, VerifyingKey), Vote> {
    votes
        .iter()
        .filter(|((track, round), _)| *round == rounds.get(track).copied().unwrap_or_default())
        .flat_map(|((track, _), cast)| {
            cast.iter()
                .filter(|(_, (_, vote))| *vote != Vote::Cleared)
                .map(|(voter, (_, vote))| (((*track).clone(), *voter), *vote))
        })
        .collect()
}

/// Who holds each term: the claim with the lowest id.
fn holders(ops: &BTreeMap<Hash, &Op>) -> BTreeMap<u64, VerifyingKey> {
    let mut holders = BTreeMap::new();
    // The map iterates in id order, so the first claim seen for a term is the
    // one with the lowest id.
    for op in ops.values() {
        if let Action::ClaimPlayer { term } = op.action {
            holders.entry(term).or_insert(op.author);
        }
    }
    holders
}

/// Every `TrackStarted` from the holder of its term, in play order.
fn started<'a>(ops: &BTreeMap<Hash, &'a Op>, holders: &BTreeMap<u64, VerifyingKey>) -> Vec<&'a Op> {
    let mut started: Vec<(u64, u64, Hash, &Op)> = ops
        .values()
        .filter_map(|op| match &op.action {
            Action::TrackStarted { term, .. } if holders.get(term) == Some(&op.author) => {
                Some((*term, op.seq, op.id, *op))
            }
            _ => None,
        })
        .collect();
    started.sort_unstable_by_key(|(term, seq, id, _)| (*term, *seq, *id));
    started.into_iter().map(|(_, _, _, op)| op).collect()
}

/// The adds that were not taken back, with the round each is for.
fn live_adds<'a>(
    ops: &BTreeMap<Hash, &'a Op>,
    roster: &Roster,
) -> BTreeMap<&'a TrackId, Vec<(&'a Op, u32)>> {
    let taken_back: BTreeSet<Hash> = ops
        .values()
        .filter_map(|op| {
            let Action::RemoveTrack { add } = op.action else {
                return None;
            };
            let added = ops.get(&add)?;
            let allowed = added.author == op.author || roster.is_host(&op.author);
            (allowed && matches!(added.action, Action::AddTrack { .. })).then_some(add)
        })
        .collect();

    let mut adds: BTreeMap<&TrackId, Vec<(&Op, u32)>> = BTreeMap::new();
    for op in ops.values().copied() {
        if let Action::AddTrack { track, round, .. } = &op.action {
            if !taken_back.contains(&op.id) {
                adds.entry(track).or_default().push((op, *round));
            }
        }
    }
    adds
}

/// Each member's latest vote, by track and round.
fn latest_votes<'a>(ops: &BTreeMap<Hash, &'a Op>) -> BTreeMap<(&'a TrackId, u32), Cast<'a>> {
    let mut votes: BTreeMap<(&TrackId, u32), Cast> = BTreeMap::new();
    for op in ops.values().copied() {
        if let Action::Vote { track, round, vote } = &op.action {
            let cast = votes.entry((track, *round)).or_default();
            let newer = cast
                .get(&op.author)
                .is_none_or(|(latest, _)| (op.seq, op.id) > (latest.seq, latest.id));
            if newer {
                cast.insert(op.author, (op, *vote));
            }
        }
    }
    votes
}

/// Net votes, leaving out one member's own vote if asked.
fn tally(cast: Option<&Cast>, except: Option<&VerifyingKey>) -> i64 {
    cast.into_iter()
        .flatten()
        .filter(|(voter, _)| Some(*voter) != except)
        .map(|(_, (_, vote))| vote.score())
        .sum()
}

/// The player: the holder of the highest term.
fn player(ops: &BTreeMap<Hash, &Op>, holders: &BTreeMap<u64, VerifyingKey>) -> Option<Player> {
    let (term, member) = holders.last_key_value()?;
    // In id order the first claim found is the one that won the term.
    let claim = ops.values().find(|op| {
        op.author == *member
            && matches!(op.action, Action::ClaimPlayer { term: claimed } if claimed == *term)
    })?;
    Some(Player {
        member: *member,
        term: *term,
        claimed_at: claim.timestamp,
    })
}

/// Spends by what the player said: the accepted ones as who pays and how
/// much, and the ones still waiting for an answer.
fn spends(
    ops: &BTreeMap<Hash, &Op>,
    holders: &BTreeMap<u64, VerifyingKey>,
) -> (Vec<(VerifyingKey, i64)>, Vec<Unsettled>) {
    let mut answers: Vec<(u64, u64, Hash, Hash, bool)> = ops
        .values()
        .filter_map(|op| match op.action {
            Action::SpendSettled {
                spend,
                term,
                accepted,
            } if holders.get(&term) == Some(&op.author) => {
                Some((term, op.seq, op.id, spend, accepted))
            }
            _ => None,
        })
        .collect();
    answers.sort_unstable();

    let mut settled: BTreeMap<Hash, bool> = BTreeMap::new();
    for (_, _, _, spend, accepted) in answers {
        settled.entry(spend).or_insert(accepted);
    }

    let mut accepted = Vec::new();
    let mut waiting = Vec::new();
    for op in ops.values() {
        let Action::Spend { amount } = op.action else {
            continue;
        };
        match settled.get(&op.id) {
            Some(true) => accepted.push((op.author, i64::from(amount))),
            Some(false) => {}
            None => waiting.push((op.timestamp, op.id, op.author, amount)),
        }
    }
    waiting.sort_unstable();
    let unsettled = waiting
        .into_iter()
        .map(|(_, id, by, amount)| Unsettled { id, by, amount })
        .collect();
    (accepted, unsettled)
}

#[cfg(test)]
mod tests;
