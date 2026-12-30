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
//! - **Line-up.** Each `TrackLinedUp` a player wrote fixes one more track to
//!   follow what plays, in the order they were written, whatever the votes
//!   say later. It counts while its author is the player, until that track or
//!   one lined up after it plays. See [`LinedUp`].
//! - **Tracks.** In a round, a track belongs to whoever added it first for
//!   that round, among the adds that were not taken back. With no add for the
//!   round, it still belongs to its owner of the round before.
//! - **Queue.** A track waits in its current round if it was added for that
//!   round or holds a vote from it. Highest score first, then longest
//!   waiting. The track that is playing does not wait.
//! - **Points.** Everyone starts with 50. A track's owner earns each vote
//!   others cast on it, earns its score again when it plays, and loses 5 when
//!   the host skips it. A member's vote on their own track earns them nothing.
//!   A spend costs points only once the player accepts it. See
//!   [`crate::spend`] for what points buy.
//! - **Front of the queue.** Tracks that cut the line come first, in the
//!   order the players accepted them, then the winners of duels, in the
//!   order the duels closed (see [`crate::duel`]), then everything else by
//!   score.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use p2panda_core::{Hash, VerifyingKey};

use crate::duel::{self, Call, Closed, Duel, Opened};
use crate::hosting::{hosting, Host, Hosting};
use crate::op::{Action, Ending, HostAction, Op, Purchase, Rules, TrackId, TrackInfo, Vote};
use crate::player::TAKEOVER_AFTER;
use crate::spend::{self, Spent, Unsettled, BOOST, SHIELD_FOR};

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

/// A track the player started.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Play {
    /// Id of the `TrackStarted` operation.
    pub id: Hash,
    pub track: TrackId,
    pub by: VerifyingKey,
    pub term: u64,
    /// The player's clock when it started, in microseconds. For a track
    /// the speaker moved on to by itself: the time the player wrote it down,
    /// less how far in the speaker was.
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

/// What comes out of the speaker, written down or not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OnAir {
    pub track: TrackId,
    /// The player's clock when it started, in microseconds.
    pub started_at: u64,
    pub duration_ms: u32,
    /// Whose track it is.
    pub added_by: Option<VerifyingKey>,
    /// How many of the held tracks the speaker has begun: this one and those
    /// before it. 0 while the last play goes on.
    begun: usize,
}

impl OnAir {
    /// When the track is over on the player's clock, in microseconds.
    #[must_use]
    pub fn ends_at(&self) -> u64 {
        self.started_at
            .saturating_add(u64::from(self.duration_ms) * 1_000)
    }
}

/// A track the player handed to its speaker's own queue, to follow what
/// plays and what was handed over before it.
///
/// A speaker cannot be told to forget a track in its queue, so from here on
/// the track and its place are fixed. Only a line-up of the player counts: a new
/// player has another speaker, with nothing in its queue.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinedUp {
    /// Id of the `TrackLinedUp` operation.
    pub id: Hash,
    pub track: TrackId,
    pub term: u64,
    /// The track's length as Spotify gave it to the player.
    pub duration_ms: u32,
    /// The player's clock when it lined the track up, in microseconds.
    pub at: u64,
    /// `false` when the track stopped waiting since: it was taken back, or
    /// its owner was removed or went home with it. The speaker still has it.
    pub stands: bool,
}

impl LinedUp {
    /// The track's length, in microseconds.
    pub(crate) fn length(&self) -> u64 {
        u64::from(self.duration_ms) * 1_000
    }
}

/// A track waiting to be played.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Queued {
    pub track: TrackId,
    /// Id of the `AddTrack` the track belongs to this round.
    pub add: Hash,
    pub added_by: VerifyingKey,
    /// Net votes, plus what was bought as boost.
    pub score: i64,
    /// The part of the score that was bought.
    pub boost: i64,
    /// Why the track is at the front of the queue, if it was put there.
    pub pinned: Option<Pinned>,
    /// Until when the track cannot be voted out, in microseconds on the
    /// player's clock.
    pub shielded_until: Option<u64>,
    /// A member bought a duel for this track and it has not happened yet.
    pub duel_called: bool,
    /// The player lined it up: its place is fixed, whatever happens to its
    /// score.
    pub lined_up: bool,
}

/// Why a track is at the front of the queue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pinned {
    CutTheLine,
    DuelWinner,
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
    /// The tracks the player's speaker still holds and moves on to by
    /// itself, first to last.
    pub lined_up: Vec<LinedUp>,
    /// Spends waiting for the player's answer, oldest first.
    pub unsettled: Vec<Unsettled>,
    /// The spends the players accepted, in the order they were accepted.
    pub spent: Vec<Spent>,
    /// Every duel, in the order the players opened them.
    pub duels: Vec<Duel>,
    /// The duels members bought that have not been opened, oldest first.
    pub calls: Vec<Call>,
    /// How many tracks started since the last duel opened.
    pub plays_since_duel: u32,
    /// The tracks the party voted out, oldest first.
    pub dropped: Vec<Dropped>,
    /// How many votes stand, over every track and round.
    pub votes_cast: usize,
    /// When each member added the tracks that use a spot, oldest first.
    added: BTreeMap<VerifyingKey, Vec<u64>>,
    /// When each member bought an extra spot, on their own clock.
    extra_spots: BTreeMap<VerifyingKey, Vec<u64>>,
    rounds: BTreeMap<TrackId, u32>,
    info: BTreeMap<TrackId, TrackInfo>,
    /// Each member's standing vote on a track in its current round.
    standing: BTreeMap<(TrackId, VerifyingKey), Vote>,
    earned: BTreeMap<VerifyingKey, i64>,
    /// The members a host removed.
    removed: BTreeSet<VerifyingKey>,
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

    /// What is heard now. A player whose phone sleeps writes nothing down
    /// while its speaker goes on, so after the last play this looks at what
    /// the speaker holds: those tracks follow each other by themselves.
    /// `None` when nothing plays.
    #[must_use]
    pub fn on_air(&self, now: u64) -> Option<OnAir> {
        let play = self.now_playing()?;
        if now < play.ends_at() {
            return (!play.skipped).then(|| OnAir {
                track: play.track.clone(),
                started_at: play.started_at,
                duration_ms: play.duration_ms,
                added_by: play.added_by,
                begun: 0,
            });
        }
        self.music_until(now)?;
        let mut started_at = play.ends_at();
        for (before, held) in self.lined_up.iter().enumerate() {
            let ends_at = started_at.saturating_add(held.length());
            if now < ends_at {
                let queued = self.queue.iter().find(|queued| queued.track == held.track);
                return Some(OnAir {
                    track: held.track.clone(),
                    started_at,
                    duration_ms: held.duration_ms,
                    added_by: queued.map(|queued| queued.added_by),
                    begun: before + 1,
                });
            }
            started_at = ends_at;
        }
        None
    }

    /// The queue without what the speaker has begun by itself.
    pub fn still_waiting(&self, now: u64) -> impl Iterator<Item = &Queued> {
        let begun = self.on_air(now).map_or(0, |on_air| on_air.begun);
        let begun = &self.lined_up[..begun];
        self.queue.iter().filter(move |queued| {
            !queued.lined_up || begun.iter().all(|held| held.track != queued.track)
        })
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

    /// Whether a host removed this member. A device does not sync with a
    /// removed member's device: what they write is not heard anyway.
    #[must_use]
    pub fn removed(&self, key: &VerifyingKey) -> bool {
        self.removed.contains(key)
    }

    /// How many of their spots a member has used, on their own clock. A
    /// track the party voted out gives its spot back, and a bought spot
    /// raises the limit for an hour.
    #[must_use]
    pub fn spots(&self, member: &VerifyingKey, now: u64) -> Spots {
        let since = now.saturating_sub(HOUR);
        let bought = self
            .extra_spots
            .get(member)
            .into_iter()
            .flatten()
            .filter(|at| **at > since)
            .count();
        let limit = match self.rules.spots_per_hour {
            0 => 0,
            limit => limit.saturating_add(u32::try_from(bought).unwrap_or(u32::MAX)),
        };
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

    /// The next moment after `now` at which [`Self::spots`] gives another
    /// answer by the clock alone: a track or a bought spot of theirs becomes
    /// an hour old. `None` when only something they do can change it.
    #[must_use]
    pub fn spots_change_at(&self, member: &VerifyingKey, now: u64) -> Option<u64> {
        // With no limit a bought spot raises nothing.
        let bought = self
            .extra_spots
            .get(member)
            .filter(|_| self.rules.spots_per_hour > 0);
        let added = self.added.get(member);
        added
            .into_iter()
            .chain(bought)
            .flatten()
            .map(|at| at.saturating_add(HOUR))
            .filter(|passes| *passes > now)
            .min()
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
            // A track that was lined up starts by itself, whatever the
            // ending says: the party is not over before it. A player that
            // never comes back to write it down does not keep the party
            // going for ever.
            Some(_) if self.speaker_goes_on(now) => false,
            Some(_) => self.idle(now) && (self.queue.is_empty() || !self.may_start(now)),
        }
    }

    /// Whether a track of the party that was lined up is still to come, or
    /// plays without anyone having written it down yet.
    fn speaker_goes_on(&self, now: u64) -> bool {
        self.lined_up.iter().any(|next| next.stands)
            && self
                .speaker_done_at()
                .is_some_and(|done| now < done.saturating_add(TAKEOVER_AFTER))
    }

    /// When the speaker is through what plays and everything it holds, on
    /// the player's clock, in microseconds. `None` before the first play.
    pub(crate) fn speaker_done_at(&self) -> Option<u64> {
        let ends = self.now_playing()?.ends_at();
        let held = self.lined_up.iter().map(LinedUp::length);
        Some(held.fold(ends, u64::saturating_add))
    }

    /// Until when there is music with no help of the player's device, in
    /// microseconds on the player's clock: the end of what plays, plus
    /// everything its speaker holds. `None` when nothing plays.
    ///
    /// A device that sleeps writes nothing down, so this looks past the end
    /// of the last play. A skip does not shorten it while the speaker holds
    /// a track: the player has to be awake to obey it.
    #[must_use]
    pub fn music_until(&self, now: u64) -> Option<u64> {
        let stopped = matches!(self.ending, Some(closing) if closing.how == Ending::Now);
        let cut_short = self.now_playing()?.skipped && self.lined_up.is_empty();
        self.speaker_done_at()
            .filter(|done| now < *done && !stopped && !cut_short)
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
            opened,
            closed,
            plays_since_duel,
            held,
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

        let (spent, unsettled) = spend::settled(&ops, &holders);
        for spent in &spent {
            *earned.entry(spent.by).or_default() -= spent.buys.price();
        }
        let duels = duel::duels(&opened, &closed, &ops);

        let current = |track: &TrackId| {
            let round = rounds.get(track).copied().unwrap_or_default();
            owner_of(&adds, track, round)
        };
        let playing = plays.last().map(|play| &play.track);
        let bought = Bought::of(&spent, &duels);
        let by_score = waiting(&adds, &votes, &rounds, playing, &bought.boosts);
        let mut queue = queue(by_score, &bought, &rounds, current);
        let lined_up = lined_up(&held, &holders, &rounds, &mut queue);
        let calls = duel::calls(&spent, &opened, |track, round| {
            rounds.get(track).copied().unwrap_or_default() == round
                && queue.iter().any(|queued| queued.track == *track)
        });
        for queued in &mut queue {
            queued.duel_called = calls.iter().any(|call| call.track == queued.track);
        }
        let info = adds
            .keys()
            .filter_map(|track| match &current(track)?.action {
                Action::AddTrack { info, .. } => Some(((*track).clone(), info.clone())),
                _ => None,
            })
            .collect();

        let added = spots_used(&adds, &voted_out);
        let extra_spots = spots_bought(&spent);

        Self {
            host,
            rules,
            members,
            ending,
            player: player(&ops, &holders),
            plays,
            queue,
            lined_up,
            unsettled,
            spent,
            duels,
            calls,
            plays_since_duel,
            dropped,
            votes_cast,
            added,
            extra_spots,
            rounds: rounds
                .into_iter()
                .map(|(track, round)| (track.clone(), round))
                .collect(),
            info,
            standing,
            earned,
            removed,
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
    /// The duels the players opened, in order.
    opened: Vec<Opened<'a>>,
    /// The first close of each duel.
    closed: BTreeMap<Hash, Closed<'a>>,
    plays_since_duel: u32,
    /// What the speaker of the latest player to write holds, first to last.
    held: Vec<Held<'a>>,
}

/// A line-up whose track has not had its turn.
struct Held<'a> {
    op: &'a Op,
    track: &'a TrackId,
    term: u64,
    duration_ms: u32,
    /// The round the track was in when it was lined up.
    round: u32,
}

/// The line-ups that count, in order. Their tracks go to the head of the
/// queue.
fn lined_up(
    held: &[Held],
    holders: &BTreeMap<u64, VerifyingKey>,
    rounds: &BTreeMap<&TrackId, u32>,
    queue: &mut Vec<Queued>,
) -> Vec<LinedUp> {
    let term = holders.keys().next_back();
    let mut place = 0;
    let mut lined_up = Vec::new();
    // A new player has another speaker, with nothing in its queue.
    for held in held.iter().filter(|held| Some(&held.term) == term) {
        let same_round = rounds.get(held.track).copied().unwrap_or_default() == held.round;
        let waits = queue
            .iter()
            .position(|queued| queued.track == *held.track)
            .filter(|_| same_round);
        if let Some(at) = waits {
            let mut next = queue.remove(at);
            next.lined_up = true;
            queue.insert(place, next);
            place += 1;
        }
        lined_up.push(LinedUp {
            id: held.op.id,
            track: held.track.clone(),
            term: held.term,
            duration_ms: held.duration_ms,
            at: held.op.timestamp,
            stands: waits.is_some(),
        });
    }
    lined_up
}

/// When each member added the tracks that use a spot, oldest first.
fn spots_used(
    adds: &BTreeMap<&TrackId, Vec<(&Op, u32)>>,
    voted_out: &BTreeSet<(&TrackId, u32)>,
) -> BTreeMap<VerifyingKey, Vec<u64>> {
    let mut added: BTreeMap<VerifyingKey, Vec<u64>> = BTreeMap::new();
    for (track, track_adds) in adds {
        for (add, round) in track_adds {
            if !voted_out.contains(&(*track, *round)) {
                added.entry(add.author).or_default().push(add.timestamp);
            }
        }
    }
    for times in added.values_mut() {
        times.sort_unstable();
    }
    added
}

/// When each member bought an extra spot, on their own clock.
fn spots_bought(spent: &[Spent]) -> BTreeMap<VerifyingKey, Vec<u64>> {
    let mut bought: BTreeMap<VerifyingKey, Vec<u64>> = BTreeMap::new();
    for spent in spent {
        if spent.buys == Purchase::ExtraSpot {
            bought.entry(spent.by).or_default().push(spent.spent_at);
        }
    }
    bought
}

/// The queue in play order: the tracks that were put at the front, in the
/// order they were put there, then everything else by score.
fn queue<'a>(
    by_score: Vec<(i64, &'a TrackId)>,
    bought: &Bought,
    rounds: &BTreeMap<&TrackId, u32>,
    owner: impl Fn(&TrackId) -> Option<&'a Op>,
) -> Vec<Queued> {
    let place = |at: &(TrackId, u32)| bought.front.iter().position(|(pin, _)| pin == at);
    let mut queue: Vec<(usize, Queued)> = by_score
        .into_iter()
        .filter_map(|(score, track)| {
            let add = owner(track)?;
            let at = (
                track.clone(),
                rounds.get(track).copied().unwrap_or_default(),
            );
            let place = place(&at);
            let queued = Queued {
                track: track.clone(),
                add: add.id,
                added_by: add.author,
                score,
                boost: bought.boosts.get(&at).copied().unwrap_or_default(),
                pinned: place.map(|place| bought.front[place].1),
                shielded_until: bought.shields.get(&at).copied(),
                duel_called: false,
                lined_up: false,
            };
            Some((place.unwrap_or(usize::MAX), queued))
        })
        .collect();
    // The sort is stable, so everything not at the front keeps its order.
    queue.sort_by_key(|(place, _)| *place);
    queue.into_iter().map(|(_, queued)| queued).collect()
}

/// What accepted spends and decided duels do to the queue, by track and
/// round.
struct Bought {
    boosts: BTreeMap<(TrackId, u32), i64>,
    shields: BTreeMap<(TrackId, u32), u64>,
    /// The tracks at the front of the queue, first to last.
    front: Vec<((TrackId, u32), Pinned)>,
}

impl Bought {
    fn of(spent: &[Spent], duels: &[Duel]) -> Self {
        let mut bought = Self {
            boosts: BTreeMap::new(),
            shields: BTreeMap::new(),
            front: Vec::new(),
        };
        for spent in spent {
            match &spent.buys {
                Purchase::Boost { track, round } => {
                    *bought.boosts.entry((track.clone(), *round)).or_default() += BOOST;
                }
                Purchase::Shield { track, round } => {
                    let until = bought.shields.entry((track.clone(), *round)).or_default();
                    *until = (*until).max(spent.settled_at.saturating_add(SHIELD_FOR));
                }
                Purchase::CutTheLine { track, round } => {
                    bought
                        .front
                        .push(((track.clone(), *round), Pinned::CutTheLine));
                }
                Purchase::Duel { .. } | Purchase::ExtraSpot => {}
            }
        }
        for duel in duels {
            let winner = duel
                .result
                .as_ref()
                .and_then(|result| result.winner.clone());
            if let (Some(winner), Some(round)) = (winner, duel.prize) {
                bought.front.push(((winner, round), Pinned::DuelWinner));
            }
        }
        bought
    }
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
        opened: Vec::new(),
        closed: BTreeMap::new(),
        plays_since_duel: 0,
        held: Vec::new(),
    };
    for op in records {
        match &op.action {
            Action::TrackStarted {
                track,
                term,
                duration_ms,
                progress_ms,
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
                    started_at: op.timestamp.saturating_sub(u64::from(*progress_ms) * 1_000),
                    duration_ms: *duration_ms,
                    skipped: was_skipped,
                    added_by: owner,
                    score: tally(cast, None),
                });
                *round += 1;
                played.plays_since_duel = played.plays_since_duel.saturating_add(1);
                take_off(&mut played.held, track, *term);
            }
            // It goes behind what the speaker holds already: a speaker
            // cannot be told to forget what is in its queue.
            Action::TrackLinedUp {
                track,
                term,
                duration_ms,
            } if !played.plays.is_empty() => {
                played.held.retain(|held| held.term == *term);
                if played.held.iter().all(|held| held.track != track) {
                    played.held.push(Held {
                        op,
                        track,
                        term: *term,
                        duration_ms: *duration_ms,
                        round: played.rounds.get(track).copied().unwrap_or_default(),
                    });
                }
            }
            Action::DuelOpened { a, b, .. } if a != b => {
                let round = |track| played.rounds.get(track).copied().unwrap_or_default();
                played.opened.push(Opened {
                    op,
                    rounds: (round(a), round(b)),
                });
                played.plays_since_duel = 0;
            }
            Action::DuelClosed { duel, winner, .. } if !played.closed.contains_key(duel) => {
                // Only a duel that was opened before it, in the players' own
                // order, can be closed.
                let Some(opened) = played.opened.iter().find(|opened| opened.op.id == *duel) else {
                    continue;
                };
                let Action::DuelOpened { a, b, .. } = &opened.op.action else {
                    continue;
                };
                let prize = winner.as_ref().and_then(|winner| {
                    let at_opening = match winner {
                        winner if winner == a => opened.rounds.0,
                        winner if winner == b => opened.rounds.1,
                        _ => return None,
                    };
                    let now = played.rounds.get(winner).copied().unwrap_or_default();
                    (now == at_opening).then_some(at_opening)
                });
                played.closed.insert(*duel, Closed { op, prize });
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

/// What a play leaves in the speaker's queue.
///
/// A speaker goes through its queue in order, so everything up to the track
/// that started has had its turn. The rest stays, also when the player
/// started that track by hand: that does not empty the speaker's queue. A
/// player starts a track it did not line up only when its speaker has come
/// to the end of its queue or fell silent, so then nothing stays.
fn take_off(held: &mut Vec<Held>, started: &TrackId, term: u64) {
    held.retain(|held| held.term == term);
    let through = held.iter().position(|held| held.track == started);
    held.drain(..through.map_or(held.len(), |at| at + 1));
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

/// The tracks that wait, by score, each with its score: net votes plus
/// what was bought as boost.
///
/// A track waits in its current round if it was added for that round or
/// holds a vote from it. The track that is playing does not wait.
fn waiting<'a>(
    adds: &BTreeMap<&'a TrackId, Vec<(&'a Op, u32)>>,
    votes: &BTreeMap<(&'a TrackId, u32), Cast<'a>>,
    rounds: &BTreeMap<&TrackId, u32>,
    playing: Option<&TrackId>,
    boosts: &BTreeMap<(TrackId, u32), i64>,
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
            let boost = boosts
                .get(&((*track).clone(), round))
                .copied()
                .unwrap_or_default();
            waiting.push((Reverse(tally(cast, None) + boost), since, *track));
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

/// Every `TrackStarted`, `TrackLinedUp`, `TrackDropped`, `DuelOpened` and
/// `DuelClosed` from the holder of its term, in the order the players wrote
/// them.
fn records<'a>(ops: &BTreeMap<Hash, &'a Op>, holders: &BTreeMap<u64, VerifyingKey>) -> Vec<&'a Op> {
    let mut records: Vec<(u64, u64, Hash, &Op)> = ops
        .values()
        .filter_map(|op| match &op.action {
            Action::TrackStarted { term, .. }
            | Action::TrackLinedUp { term, .. }
            | Action::TrackDropped { term, .. }
            | Action::DuelOpened { term, .. }
            | Action::DuelClosed { term, .. }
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

#[cfg(test)]
mod tests;
