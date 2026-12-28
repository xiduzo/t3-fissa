//! The party: one state from everyone's operations.
//!
//! Every rule here is chosen so that the result does not depend on the order
//! operations arrive in:
//!
//! - **Host.** See [`crate::hosting`]. What hosts did is one line with no
//!   forks, so the latest rules and the latest word on ending are the last in
//!   that line.
//! - **Members.** Operations from a member a host removed are not heard,
//!   apart from what they did as a host. The host is never removed. An
//!   operation seen twice counts once. A member is here from their `Hello`
//!   until their `Leave`.
//! - **Player.** The claim with the lowest id holds its term. The holder of
//!   the highest term is the player.
//! - **Plays.** A `TrackStarted` or `TrackDropped` counts only from the
//!   holder of its term. They are ordered by term, then by position in the
//!   player's log. Each one ends the track's round. The last play is what is
//!   playing now.
//! - **Tracks.** In a round, a track belongs to whoever added it first for
//!   that round, among the adds that were not taken back. With no add for the
//!   round, it still belongs to its owner of the round before.
//! - **Queue.** A track waits in its current round if it was added for that
//!   round or holds a vote from it. Highest score first, then longest
//!   waiting. The track that is playing does not wait.
//! - **Points.** Everyone starts with 50. A track's owner earns each vote
//!   others cast on it, earns its score again when it plays, and loses 5 when
//!   the host skips it. A member's vote on their own track earns them nothing.
//!   A spend costs points only once the player accepts it.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use p2panda_core::{Hash, VerifyingKey};

use crate::hosting::{hosting, Host, Hosting};
use crate::op::{Action, Ending, HostAction, Op, Rules, TrackId, TrackInfo, Vote};

/// What every member starts with.
pub const STARTING_BALANCE: i64 = 50;

/// What a track's owner loses when the host skips it.
pub const SKIP_PENALTY: i64 = -5;

/// An hour, in microseconds: how long an add uses a spot.
pub const HOUR: u64 = 3_600_000_000;

/// The most characters of a name that are shown.
pub const NAME_LENGTH: usize = 40;

/// Someone who said hello.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Member {
    pub key: VerifyingKey,
    pub name: String,
    pub image: Option<String>,
    /// Their clock at their first hello, in microseconds.
    pub joined_at: u64,
    /// `false` once they said they went home.
    pub here: bool,
}

/// How many tracks a member added in the last hour, against the limit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spots {
    pub used: u32,
    /// 0 is no limit.
    pub limit: u32,
    /// When a member who is out of spots gets one back, in microseconds.
    pub frees_at: Option<u64>,
}

/// The host's word that the party is ending.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Closing {
    pub how: Ending,
    /// The host's clock when they said it, in microseconds.
    pub at: u64,
}

/// A waiting track the player took out because the party voted it down.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dropped {
    /// Id of the `TrackDropped` operation.
    pub id: Hash,
    pub track: TrackId,
    pub added_by: Option<VerifyingKey>,
    /// The player's clock when it happened, in microseconds.
    pub at: u64,
}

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
    /// Whose track it was in the round that played.
    pub added_by: Option<VerifyingKey>,
    /// The track's score when it started.
    pub score: i64,
}

impl Play {
    /// When the track is over on the player's clock, in microseconds.
    #[must_use]
    pub fn ends_at(&self) -> u64 {
        self.started_at
            .saturating_add(u64::from(self.duration_ms).saturating_mul(1_000))
    }
}

/// A track waiting to be played.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Queued {
    pub track: TrackId,
    /// Id of the `AddTrack` the track belongs to this round.
    pub add: Hash,
    pub added_by: VerifyingKey,
    pub score: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Party {
    pub host: Host,
    pub rules: Rules,
    /// Everyone who said hello and was not removed, first to arrive first.
    pub members: Vec<Member>,
    /// Set while the host is ending the party.
    pub ending: Option<Closing>,
    pub player: Option<Player>,
    /// Everything that played, oldest first.
    pub plays: Vec<Play>,
    /// What plays next, first to last.
    pub queue: Vec<Queued>,
    /// Spends waiting for the player's answer, oldest first.
    pub unsettled: Vec<Unsettled>,
    /// The tracks the party voted out, oldest first.
    pub dropped: Vec<Dropped>,
    /// How many votes stand, over every track and round.
    pub votes_cast: usize,
    /// When each member added the tracks that use a spot, oldest first.
    added: BTreeMap<VerifyingKey, Vec<u64>>,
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

    /// Who a member is, if they said hello.
    #[must_use]
    pub fn member(&self, key: &VerifyingKey) -> Option<&Member> {
        self.members.iter().find(|member| member.key == *key)
    }

    /// How many of their spots a member has used, on their own clock. A
    /// track the party voted out gives its spot back.
    #[must_use]
    pub fn spots(&self, member: &VerifyingKey, now: u64) -> Spots {
        let limit = self.rules.spots_per_hour;
        let since = now.saturating_sub(HOUR);
        let recent: Vec<u64> = self
            .added
            .get(member)
            .into_iter()
            .flatten()
            .copied()
            .filter(|at| *at > since)
            .collect();
        let used = u32::try_from(recent.len()).unwrap_or(u32::MAX);
        // A spot is free again once enough adds are older than an hour.
        let frees_at = (limit > 0 && used >= limit)
            .then(|| recent.get((used - limit) as usize).copied())
            .flatten()
            .map(|at| at.saturating_add(HOUR));
        Spots {
            used,
            limit,
            frees_at,
        }
    }

    /// Whether nothing is playing, by the player's clock.
    #[must_use]
    pub fn idle(&self, now: u64) -> bool {
        self.now_playing()
            .is_none_or(|play| play.skipped || now >= play.ends_at())
    }

    /// Whether the player may start another track: `false` once the ending
    /// the host chose has no room for one.
    #[must_use]
    pub fn may_start(&self, now: u64) -> bool {
        match self.ending {
            None => true,
            Some(Closing {
                how: Ending::Now, ..
            }) => false,
            Some(Closing {
                how: Ending::WindDown { until },
                ..
            }) => now < until,
            Some(Closing {
                how: Ending::LastTrack,
                at,
            }) => !self.plays.iter().any(|play| play.started_at >= at),
        }
    }

    /// Whether the party has ended.
    #[must_use]
    pub fn over(&self, now: u64) -> bool {
        match self.ending {
            None => false,
            Some(Closing {
                how: Ending::Now, ..
            }) => true,
            Some(_) => self.idle(now) && (self.queue.is_empty() || !self.may_start(now)),
        }
    }

    /// A member's points.
    #[must_use]
    pub fn balance(&self, member: &VerifyingKey) -> i64 {
        STARTING_BALANCE + self.earned.get(member).copied().unwrap_or_default()
    }

    /// Builds the party from every operation known so far. `owner` is the
    /// member who started it, as the invite names them.
    #[must_use]
    pub fn fold<'a>(owner: &VerifyingKey, ops: impl IntoIterator<Item = &'a Op>) -> Self {
        let all: BTreeMap<Hash, &'a Op> = ops.into_iter().map(|op| (op.id, op)).collect();
        let Hosting { host, acts } = hosting(*owner, &all);

        let Decided {
            rules,
            ending,
            removed,
            skipped,
            taken_back,
        } = decided(acts, &host);
        let ops: BTreeMap<Hash, &'a Op> = all
            .into_iter()
            .filter(|(_, op)| !removed.contains(&op.author))
            .collect();

        let (members, left_without) = members(&ops);
        let holders = holders(&ops);
        let adds = live_adds(&ops, &taken_back, &left_without);
        let votes = latest_votes(&ops);

        let Played {
            plays,
            dropped,
            voted_out,
            rounds,
            mut earned,
        } = played(&records(&ops, &holders), &adds, &votes, &skipped);

        // Votes received. A vote for a round the track has not reached earns
        // nothing, or one member could vote in a thousand rounds at once.
        let mut votes_cast = 0;
        for ((track, round), cast) in &votes {
            votes_cast += cast
                .values()
                .filter(|(_, vote)| *vote != Vote::Cleared)
                .count();
            let reached = rounds.get(track).copied().unwrap_or_default();
            if let (true, Some(owner)) = (*round <= reached, owner_of(&adds, track, *round)) {
                *earned.entry(owner.author).or_default() += tally(Some(cast), Some(&owner.author));
            }
        }

        let standing = standing(&votes, &rounds);

        let (accepted, unsettled) = spends(&ops, &holders);
        for (member, amount) in accepted {
            *earned.entry(member).or_default() -= amount;
        }

        let playing = plays.last().map(|play| &play.track);
        let waiting = waiting(&adds, &votes, &rounds, playing);
        let current = |track: &TrackId| {
            let round = rounds.get(track).copied().unwrap_or_default();
            owner_of(&adds, track, round)
        };

        let queue = waiting
            .into_iter()
            .filter_map(|(score, track)| {
                let add = current(track)?;
                Some(Queued {
                    track: track.clone(),
                    add: add.id,
                    added_by: add.author,
                    score,
                })
            })
            .collect();
        let info = adds
            .keys()
            .filter_map(|track| match &current(track)?.action {
                Action::AddTrack { info, .. } => Some(((*track).clone(), info.clone())),
                _ => None,
            })
            .collect();

        let mut added: BTreeMap<VerifyingKey, Vec<u64>> = BTreeMap::new();
        for (track, track_adds) in &adds {
            for (add, round) in track_adds {
                if !voted_out.contains(&(*track, *round)) {
                    added.entry(add.author).or_default().push(add.timestamp);
                }
            }
        }
        for times in added.values_mut() {
            times.sort_unstable();
        }

        Self {
            host,
            rules,
            members,
            ending,
            player: player(&ops, &holders),
            plays,
            queue,
            unsettled,
            dropped,
            votes_cast,
            added,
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

/// What the hosts decided, from everything they did, oldest first.
struct Decided {
    rules: Rules,
    ending: Option<Closing>,
    removed: BTreeSet<VerifyingKey>,
    /// Plays cut short, by the id of their `TrackStarted`.
    skipped: BTreeSet<Hash>,
    /// Adds a host took back, by id.
    taken_back: BTreeSet<Hash>,
}

fn decided(acts: Vec<(&Op, &HostAction)>, host: &Host) -> Decided {
    let mut decided = Decided {
        rules: Rules::default(),
        ending: None,
        removed: BTreeSet::new(),
        skipped: BTreeSet::new(),
        taken_back: BTreeSet::new(),
    };
    for (op, does) in acts {
        match does {
            HostAction::SetRules(rules) => decided.rules = rules.clone(),
            HostAction::End { how } => {
                decided.ending = how.map(|how| Closing {
                    how,
                    at: op.timestamp,
                });
            }
            HostAction::Remove { member } => {
                decided.removed.insert(*member);
            }
            HostAction::Skip { play } => {
                decided.skipped.insert(*play);
            }
            HostAction::RemoveTrack { add } => {
                decided.taken_back.insert(*add);
            }
            HostAction::HandOver { .. } => {}
        }
    }
    decided.removed.remove(&host.member);
    decided.rules.name = decided.rules.name.chars().take(NAME_LENGTH).collect();
    decided
}

/// What the players recorded, and what it did to rounds and points.
struct Played<'a> {
    plays: Vec<Play>,
    dropped: Vec<Dropped>,
    /// The rounds that ended with the track voted out.
    voted_out: BTreeSet<(&'a TrackId, u32)>,
    /// The round each track is in now.
    rounds: BTreeMap<&'a TrackId, u32>,
    earned: BTreeMap<VerifyingKey, i64>,
}

fn played<'a>(
    records: &[&'a Op],
    adds: &BTreeMap<&'a TrackId, Vec<(&'a Op, u32)>>,
    votes: &BTreeMap<(&'a TrackId, u32), Cast<'a>>,
    skipped: &BTreeSet<Hash>,
) -> Played<'a> {
    let mut played = Played {
        plays: Vec::new(),
        dropped: Vec::new(),
        voted_out: BTreeSet::new(),
        rounds: BTreeMap::new(),
        earned: BTreeMap::new(),
    };
    for op in records {
        match &op.action {
            Action::TrackStarted {
                track,
                term,
                duration_ms,
            } => {
                let round = played.rounds.entry(track).or_default();
                let owner = owner_of(adds, track, *round).map(|add| add.author);
                let cast = votes.get(&(track, *round));
                let was_skipped = skipped.contains(&op.id);
                if let Some(owner) = owner {
                    let penalty = if was_skipped { SKIP_PENALTY } else { 0 };
                    *played.earned.entry(owner).or_default() += tally(cast, Some(&owner)) + penalty;
                }
                played.plays.push(Play {
                    id: op.id,
                    track: track.clone(),
                    by: op.author,
                    term: *term,
                    started_at: op.timestamp,
                    duration_ms: *duration_ms,
                    skipped: was_skipped,
                    added_by: owner,
                    score: tally(cast, None),
                });
                *round += 1;
            }
            Action::TrackDropped { track, .. } => {
                let round = played.rounds.entry(track).or_default();
                played.dropped.push(Dropped {
                    id: op.id,
                    track: track.clone(),
                    added_by: owner_of(adds, track, *round).map(|add| add.author),
                    at: op.timestamp,
                });
                played.voted_out.insert((track, *round));
                *round += 1;
            }
            _ => {}
        }
    }
    played
}

/// Everyone who said hello, first to arrive first. Also, for each member who
/// went home without leaving their tracks: where in their log they said so.
fn members(ops: &BTreeMap<Hash, &Op>) -> (Vec<Member>, BTreeMap<VerifyingKey, u64>) {
    // What each member said about being here, in the order they said it.
    let mut said: BTreeMap<VerifyingKey, Vec<&Op>> = BTreeMap::new();
    for op in ops.values().copied() {
        if matches!(op.action, Action::Hello { .. } | Action::Leave { .. }) {
            said.entry(op.author).or_default().push(op);
        }
    }

    let mut members = Vec::new();
    let mut left_without = BTreeMap::new();
    for (key, mut said) in said {
        said.sort_unstable_by_key(|op| (op.seq, op.id));
        let took_tracks = said.iter().rev().find_map(|op| match op.action {
            Action::Leave { keep_tracks: false } => Some(op.seq),
            _ => None,
        });
        if let Some(seq) = took_tracks {
            left_without.insert(key, seq);
        }
        let mut hellos = said.iter().filter_map(|op| match &op.action {
            Action::Hello { name, image } => Some((op.timestamp, name, image)),
            _ => None,
        });
        let Some(first) = hellos.next() else { continue };
        let (_, name, image) = hellos.next_back().unwrap_or(first);
        members.push(Member {
            key,
            name: name.chars().take(NAME_LENGTH).collect(),
            image: image.clone(),
            joined_at: first.0,
            here: matches!(said.last().map(|op| &op.action), Some(Action::Hello { .. })),
        });
    }
    members.sort_unstable_by_key(|member| (member.joined_at, member.key));
    (members, left_without)
}

/// The add a track belongs to in a round: the earliest one for that round,
/// or for the nearest round before it that has one.
fn owner_of<'a>(
    adds: &BTreeMap<&TrackId, Vec<(&'a Op, u32)>>,
    track: &TrackId,
    round: u32,
) -> Option<&'a Op> {
    let adds = adds.get(track)?;
    let rounds = || adds.iter().map(|(_, for_round)| *for_round);
    let nearest = rounds()
        .filter(|for_round| *for_round <= round)
        .max()
        .or_else(|| rounds().min())?;
    adds.iter()
        .filter(|(_, for_round)| *for_round == nearest)
        .map(|(add, _)| *add)
        .min_by_key(|add| (add.timestamp, add.id))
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

/// Every `TrackStarted` and `TrackDropped` from the holder of its term, in
/// the order the players wrote them.
fn records<'a>(ops: &BTreeMap<Hash, &'a Op>, holders: &BTreeMap<u64, VerifyingKey>) -> Vec<&'a Op> {
    let mut records: Vec<(u64, u64, Hash, &Op)> = ops
        .values()
        .filter_map(|op| match &op.action {
            Action::TrackStarted { term, .. } | Action::TrackDropped { term, .. }
                if holders.get(term) == Some(&op.author) =>
            {
                Some((*term, op.seq, op.id, *op))
            }
            _ => None,
        })
        .collect();
    records.sort_unstable_by_key(|(term, seq, id, _)| (*term, *seq, *id));
    records.into_iter().map(|(_, _, _, op)| op).collect()
}

/// The adds that still count, with the round each is for. An add stops
/// counting when its author or a host takes it back, and when its author
/// goes home without leaving their tracks.
fn live_adds<'a>(
    ops: &BTreeMap<Hash, &'a Op>,
    by_a_host: &BTreeSet<Hash>,
    left_without: &BTreeMap<VerifyingKey, u64>,
) -> BTreeMap<&'a TrackId, Vec<(&'a Op, u32)>> {
    let by_its_author: BTreeSet<Hash> = ops
        .values()
        .filter_map(|op| {
            let Action::RemoveTrack { add } = op.action else {
                return None;
            };
            (ops.get(&add)?.author == op.author).then_some(add)
        })
        .collect();

    let mut adds: BTreeMap<&TrackId, Vec<(&Op, u32)>> = BTreeMap::new();
    for op in ops.values().copied() {
        if let Action::AddTrack { track, round, .. } = &op.action {
            let taken_back = by_its_author.contains(&op.id) || by_a_host.contains(&op.id);
            let went_home = left_without
                .get(&op.author)
                .is_some_and(|left| op.seq < *left);
            if !taken_back && !went_home {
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
