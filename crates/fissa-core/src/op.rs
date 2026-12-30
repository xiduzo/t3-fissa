//! Operations: the signed facts members write to their logs.

use p2panda_core::{Hash, VerifyingKey};
use serde::{Deserialize, Serialize};

/// A Spotify track id: the base-62 id, not the `spotify:track:` URI.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct TrackId(pub String);

/// How a track is shown: what the member who added it saw in their search
/// results. It travels with the add, so a device without a Spotify sign-in
/// can still show the queue.
///
/// It is a claim by the adder. The player asks Spotify for the real length
/// before it starts a track.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackInfo {
    pub name: String,
    pub artists: Vec<String>,
    /// Cover art.
    pub image: Option<String>,
    pub duration_ms: u32,
    /// Spotify marks the track as explicit.
    #[serde(default)]
    pub explicit: bool,
}

/// What the host decides for everyone.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rules {
    /// What the Fissa is called. Empty until the host names it.
    pub name: String,
    /// How many tracks one member may add in an hour. 0 is no limit.
    pub spots_per_hour: u32,
    /// A waiting track with this score or lower is dropped. 0 or higher
    /// drops nothing.
    pub skip_at: i32,
    /// A duel after every so many plays. `None` is no duels.
    pub duel_every: Option<u32>,
    /// Whether tracks Spotify marks as explicit may be added.
    pub explicit: bool,
}

impl Default for Rules {
    fn default() -> Self {
        Self {
            name: String::new(),
            spots_per_hour: 5,
            skip_at: -3,
            duel_every: Some(6),
            explicit: false,
        }
    }
}

/// How the host ends the party.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ending {
    /// No new tracks. The next track to start is the last one.
    LastTrack,
    /// No new tracks. The queue plays until it is empty or until this time,
    /// in microseconds on the host's clock.
    WindDown { until: u64 },
    /// The music stops.
    Now,
}

/// What only the host may do.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HostAction {
    /// Makes another member the host. They hold the next term.
    HandOver {
        to: VerifyingKey,
    },
    SetRules(Rules),
    /// Removes a member. Nothing they wrote counts any more.
    Remove {
        member: VerifyingKey,
    },
    /// Takes back someone's `AddTrack`, named by its id.
    RemoveTrack {
        add: Hash,
    },
    /// Cuts a play short, named by the id of its `TrackStarted`.
    Skip {
        play: Hash,
    },
    /// Starts the end of the party, or with `None` calls it off.
    End {
        how: Option<Ending>,
    },
}

/// What a member thinks of a queued track.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Vote {
    Up,
    Down,
    /// Takes an earlier vote back.
    Cleared,
}

impl Vote {
    pub(crate) const fn score(self) -> i64 {
        match self {
            Self::Up => 1,
            Self::Down => -1,
            Self::Cleared => 0,
        }
    }
}

/// What points buy. A purchase about a track names the round it is for, so
/// it cannot land on a later stay of that track in the queue.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Purchase {
    /// Extra score for one's own waiting track.
    Boost { track: TrackId, round: u32 },
    /// One's own waiting track plays right after the current one.
    CutTheLine { track: TrackId, round: u32 },
    /// A duel between one's own waiting track and the one after it.
    Duel { track: TrackId, round: u32 },
    /// One more add this hour.
    ExtraSpot,
    /// One's own waiting track cannot be voted out for a while.
    Shield { track: TrackId, round: u32 },
}

/// What a member did.
///
/// A track goes through rounds. Round 0 runs until the track first plays, and
/// each play starts the next round. Adds and votes name the round they are
/// for, which is how a score starts again from zero after a play without
/// anyone having to agree on what happened first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    /// Puts a track in the queue for the given round.
    AddTrack {
        track: TrackId,
        round: u32,
        info: TrackInfo,
    },
    /// Takes back one's own `AddTrack`, named by its id.
    RemoveTrack { add: Hash },
    /// One vote per member, track and round. A later vote replaces it.
    Vote {
        track: TrackId,
        round: u32,
        vote: Vote,
    },
    /// Claims the player lease for a term: this member's Spotify account
    /// plays the music until someone claims a higher term.
    ClaimPlayer { term: u64 },
    /// The player started a track. Counts only from the member who holds
    /// `term`, and is the only record of what played.
    TrackStarted {
        track: TrackId,
        term: u64,
        duration_ms: u32,
        /// How far into the track the speaker was when the player wrote
        /// this, in milliseconds. More than 0 when the speaker moved on to a
        /// lined-up track by itself: the play began that long before the
        /// entry's time. Left out of the entry when it is 0.
        #[serde(default, skip_serializing_if = "is_zero")]
        progress_ms: u32,
    },
    /// The player fixed the track that follows the one that plays and the
    /// ones it lined up before, and handed it to its speaker's own queue.
    /// Counts only from the member who holds `term`, only after a
    /// `TrackStarted`, and not for a track the speaker still holds: what a
    /// speaker has in its queue cannot be taken out again. `duration_ms` is
    /// the track's length as Spotify gives it.
    TrackLinedUp {
        track: TrackId,
        term: u64,
        duration_ms: u32,
    },
    /// The player took a waiting track out: the party voted it down. Counts
    /// only from the member who holds `term`. The track's next round starts.
    TrackDropped { track: TrackId, term: u64 },
    /// Says the member is here, and how to show them. A later one replaces
    /// it.
    Hello { name: String, image: Option<String> },
    /// Says the member went home. With `keep_tracks` false, the tracks they
    /// added before this leave the queue with them.
    Leave { keep_tracks: bool },
    /// Something only the host may do. `term` is the host term it is done
    /// under: it counts only from the member who holds that term, and only
    /// until they hand over.
    Host { term: u64, does: HostAction },
    /// Asks to spend points on something. Costs nothing, and buys nothing,
    /// until a player settles it. The price is fixed: see
    /// [`Purchase::price`].
    Spend { buys: Purchase },
    /// The player's answer to a `Spend`. Counts only from the member who
    /// holds `term`, and the first answer stands.
    SpendSettled {
        spend: Hash,
        term: u64,
        accepted: bool,
    },
    /// The player opened a duel between two waiting tracks: `a` was ahead of
    /// `b` in the queue. Counts only from the member who holds `term`. Votes
    /// are counted until `closes_at`, in microseconds on the player's clock.
    /// `call` names the `Spend` that asked for it, if a member did.
    DuelOpened {
        term: u64,
        a: TrackId,
        b: TrackId,
        closes_at: u64,
        call: Option<Hash>,
    },
    /// A member's pick in a duel, named by the id of its `DuelOpened`. One
    /// per member and duel; a later one replaces it.
    DuelVote { duel: Hash, pick: TrackId },
    /// The player closed a duel and says how it went. Counts only from the
    /// member who holds `term`, and the first one for a duel stands. A vote
    /// the player had not seen by then does not change it.
    DuelClosed {
        term: u64,
        duel: Hash,
        /// `None` for a tie, or when a track left the queue meanwhile.
        winner: Option<TrackId>,
        a_votes: u32,
        b_votes: u32,
    },
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde hands the field over by reference"
)]
const fn is_zero(number: &u32) -> bool {
    *number == 0
}

/// One entry of a member's log, with its signature already checked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Op {
    /// Hash of the signed entry.
    pub id: Hash,
    pub author: VerifyingKey,
    /// Position in the author's own log.
    pub seq: u64,
    /// The author's clock, in microseconds. A claim, not a fact: it only
    /// breaks ties.
    pub timestamp: u64,
    pub action: Action,
}
