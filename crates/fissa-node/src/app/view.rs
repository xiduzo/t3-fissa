//! What the screens are given: the party, and what is this member's in it.

use fissa_core::{Ending, Party, Rules, TrackId, Vote, NAME_LENGTH};
use p2panda_core::VerifyingKey;
use serde::{Deserialize, Serialize};

use super::market::{Duels, Shop, Tag};
use crate::spotify::Track;

/// How a member wants to be shown. Kept on the device, and said to every
/// party the device joins.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    pub name: String,
    pub image: Option<String>,
}

/// A track with how to show it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Shown {
    pub id: String,
    pub name: String,
    pub artists: Vec<String>,
    pub image: Option<String>,
    pub duration_ms: u32,
    pub explicit: bool,
}

impl Shown {
    pub(super) fn of(party: &Party, track: &TrackId) -> Self {
        // A track whose adds were all taken back has no info left.
        party.info(track).map_or_else(
            || Self {
                id: track.0.clone(),
                name: track.0.clone(),
                artists: Vec::new(),
                image: None,
                duration_ms: 0,
                explicit: false,
            },
            |info| Self {
                id: track.0.clone(),
                name: info.name.clone(),
                artists: info.artists.clone(),
                image: info.image.clone(),
                duration_ms: info.duration_ms,
                explicit: info.explicit,
            },
        )
    }
}

impl From<Track> for Shown {
    fn from(track: Track) -> Self {
        Self {
            id: track.id.0,
            name: track.name,
            artists: track.artists,
            image: track.images.into_iter().next(),
            duration_ms: track.duration_ms,
            explicit: track.explicit,
        }
    }
}

/// A member, as a screen shows them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Person {
    pub id: String,
    /// Empty for a member who did not say their name.
    pub name: String,
    pub image: Option<String>,
    pub is_me: bool,
    pub is_host: bool,
    /// `false` once they went home.
    pub here: bool,
    /// Their clock when they arrived, in milliseconds since 1970.
    pub joined_at_ms: u64,
    /// How many of their tracks wait in the queue.
    pub tracks: usize,
    pub points: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Waiting {
    pub track: Shown,
    pub added_by: String,
    pub added_by_name: String,
    pub added_by_me: bool,
    pub score: i64,
    pub my_vote: Option<Vote>,
    /// When it starts if nothing changes, in milliseconds since 1970.
    pub starts_at_ms: u64,
    /// The part of `score` that was bought with boosts.
    pub boost: i64,
    /// What happened to the track that a row should show.
    pub tags: Vec<Tag>,
    /// Until when the party cannot vote it out, in milliseconds since 1970
    /// on the player's clock.
    pub shielded_until_ms: Option<u64>,
    /// The player handed it to its speaker: it plays next, whatever the
    /// votes do from here. Only the first track of the queue can be.
    pub lined_up: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Playing {
    pub track: Shown,
    /// The player's clock when it started, in milliseconds since 1970.
    pub started_at_ms: u64,
    pub duration_ms: u32,
    pub skipped: bool,
    pub added_by_name: String,
    pub added_by_me: bool,
}

/// The rules of the party, as the host set them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RulesView {
    pub name: String,
    pub spots_per_hour: u32,
    pub skip_at: i32,
    pub duel_every: Option<u32>,
    pub explicit: bool,
}

impl From<&Rules> for RulesView {
    fn from(rules: &Rules) -> Self {
        Self {
            name: rules.name.clone(),
            spots_per_hour: rules.spots_per_hour,
            skip_at: rules.skip_at,
            duel_every: rules.duel_every,
            explicit: rules.explicit,
        }
    }
}

impl From<RulesView> for Rules {
    fn from(rules: RulesView) -> Self {
        Self {
            name: rules.name.chars().take(NAME_LENGTH).collect(),
            spots_per_hour: rules.spots_per_hour,
            skip_at: rules.skip_at,
            duel_every: rules.duel_every,
            explicit: rules.explicit,
        }
    }
}

/// How many tracks this member added in the last hour.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpotsView {
    pub used: u32,
    /// 0 is no limit.
    pub limit: u32,
    /// When a member who is out of spots gets one back.
    pub frees_at_ms: Option<u64>,
}

/// How the host is ending the party.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "how")]
pub enum EndingView {
    LastTrack,
    #[serde(rename_all = "camelCase")]
    WindDown {
        until_ms: u64,
    },
    Now,
}

/// A hand-over, for the screen that tells everyone.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HandOver {
    pub by_name: String,
    pub at_ms: u64,
}

/// A track of this member that the party voted out.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Out {
    /// Names the drop, so a screen can remember which ones it showed.
    pub id: String,
    pub track: Shown,
    pub at_ms: u64,
}

/// A track that played, for the recap.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Won {
    pub track: Shown,
    pub score: i64,
    pub added_by_name: String,
}

/// The night in numbers.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Recap {
    pub tracks: usize,
    pub people: usize,
    pub votes: usize,
    /// The tracks that played with the highest score, best first.
    pub top: Vec<Won>,
}

/// A party on the same network that this device is not in.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Nearby {
    pub invite: String,
    pub name: String,
    pub host_name: String,
    /// How many members are there.
    pub people: u32,
    pub now_playing: Option<NearbyTrack>,
    /// Whether this device can join it. Only a party with the same
    /// protocol number can be joined.
    pub protocol: Protocol,
}

/// A party's protocol number, set against this device's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Protocol {
    /// This device can join.
    Same,
    /// The party runs a newer app: this device has to update to join.
    Newer,
    /// The party runs an older app: its members have to update first.
    Older,
}

/// The track a party nearby plays, as its beacon says it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NearbyTrack {
    pub name: String,
    pub artists: Vec<String>,
    pub image: Option<String>,
    /// Spotify marks the track as explicit.
    #[serde(default)]
    pub explicit: bool,
}

/// Everything a screen shows.
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a separate fact a screen shows"
)]
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    pub version: u64,
    pub me: String,
    /// How this member is shown. `None` until they said their name.
    pub profile: Option<Profile>,
    pub signed_in: bool,
    /// This device may become the player: its owner said so.
    pub may_play: bool,
    /// The parties this device hears on its network. The ones it can join
    /// come first, and of those the fullest.
    pub nearby: Vec<Nearby>,
    /// `None` when this device is not in a party. The rest is then empty.
    pub invite: Option<String>,
    /// What the host called the party. Empty until they do.
    pub name: String,
    pub host: Option<Person>,
    /// Set when the host is not the member who started the party.
    pub handed_over: Option<HandOver>,
    pub is_host: bool,
    pub rules: Option<RulesView>,
    /// Everyone who said hello, first to arrive first.
    pub members: Vec<Person>,
    pub points: i64,
    pub spots: SpotsView,
    /// The member whose Spotify plays the music.
    pub player: Option<String>,
    pub i_am_the_player: bool,
    /// Why this device stopped playing, if it did. Needs the user.
    pub player_stopped: Option<String>,
    pub now_playing: Option<Playing>,
    pub queue: Vec<Waiting>,
    pub ending: Option<EndingView>,
    /// The party has ended.
    pub over: bool,
    /// This member's tracks that the party voted out, oldest first.
    pub voted_out: Vec<Out>,
    pub recap: Recap,
    /// The duel that is open, the one that is coming and the last result.
    pub duels: Duels,
    /// What points buy, what this member may buy now, and what was bought.
    pub shop: Shop,
}

/// The view of a device that is in a party.
pub(super) fn inside(
    outside: View,
    invite: String,
    party: &Party,
    me: &VerifyingKey,
    now: u64,
) -> View {
    let name_of = |key: &VerifyingKey| name_of(party, key);
    let person = |key: &VerifyingKey| {
        let known = party.member(key);
        Person {
            id: key.to_hex(),
            name: known.map(|member| member.name.clone()).unwrap_or_default(),
            image: known.and_then(|member| member.image.clone()),
            is_me: key == me,
            is_host: *key == party.host.member,
            here: known.is_none_or(|member| member.here),
            joined_at_ms: known.map_or(0, |member| member.joined_at / 1_000),
            tracks: party
                .queue
                .iter()
                .filter(|queued| queued.added_by == *key)
                .count(),
            points: party.balance(key),
        }
    };

    let queue = queue(party, me, now);
    let spots = party.spots(me, now);

    View {
        invite: Some(invite),
        name: party.rules.name.clone(),
        host: Some(person(&party.host.member)),
        handed_over: party.host.made_by.map(|(by, at)| HandOver {
            by_name: name_of(&by),
            at_ms: at / 1_000,
        }),
        is_host: party.host.member == *me,
        rules: Some(RulesView::from(&party.rules)),
        members: party
            .members
            .iter()
            .map(|member| person(&member.key))
            .collect(),
        points: party.balance(me),
        spots: SpotsView {
            used: spots.used,
            limit: spots.limit,
            frees_at_ms: spots.frees_at.map(|at| at / 1_000),
        },
        player: party.player.as_ref().map(|player| player.member.to_hex()),
        i_am_the_player: party
            .player
            .as_ref()
            .is_some_and(|player| player.member == *me),
        now_playing: playing(party, me, now),
        queue,
        ending: party.ending.map(|closing| match closing.how {
            Ending::LastTrack => EndingView::LastTrack,
            Ending::WindDown { until } => EndingView::WindDown {
                until_ms: until / 1_000,
            },
            Ending::Now => EndingView::Now,
        }),
        over: party.over(now),
        voted_out: party
            .dropped
            .iter()
            .filter(|dropped| dropped.added_by == Some(*me))
            .map(|dropped| Out {
                id: dropped.id.to_hex(),
                track: Shown::of(party, &dropped.track),
                at_ms: dropped.at / 1_000,
            })
            .collect(),
        recap: recap(party),
        duels: super::market::duels(party, me),
        shop: super::market::shop(party, me, now),
        ..outside
    }
}

pub(super) fn name_of(party: &Party, key: &VerifyingKey) -> String {
    party
        .member(key)
        .map(|member| member.name.clone())
        .unwrap_or_default()
}

/// What is heard now, or else the last play, which is over.
fn playing(party: &Party, me: &VerifyingKey, now: u64) -> Option<Playing> {
    let shown =
        |track, started_at: u64, duration_ms, skipped, added_by: Option<VerifyingKey>| Playing {
            track: Shown::of(party, track),
            started_at_ms: started_at / 1_000,
            duration_ms,
            skipped,
            added_by_name: added_by
                .as_ref()
                .map(|by| name_of(party, by))
                .unwrap_or_default(),
            added_by_me: added_by == Some(*me),
        };
    if let Some(heard) = party.on_air(now) {
        return Some(shown(
            &heard.track,
            heard.started_at,
            heard.duration_ms,
            false,
            heard.added_by,
        ));
    }
    party.now_playing().map(|play| {
        shown(
            &play.track,
            play.started_at,
            play.duration_ms,
            play.skipped,
            play.added_by,
        )
    })
}

/// The queue, with when each track starts if nothing changes: after what
/// plays now and everything ahead of it.
fn queue(party: &Party, me: &VerifyingKey, now: u64) -> Vec<Waiting> {
    let mut starts_at = party.on_air(now).map_or(now, |heard| heard.ends_at());
    party
        .still_waiting(now)
        .map(|queued| {
            let track = Shown::of(party, &queued.track);
            let starts_at_ms = starts_at / 1_000;
            starts_at = starts_at.saturating_add(u64::from(track.duration_ms) * 1_000);
            Waiting {
                track,
                added_by: queued.added_by.to_hex(),
                added_by_name: name_of(party, &queued.added_by),
                added_by_me: queued.added_by == *me,
                score: queued.score,
                my_vote: party.vote(me, &queued.track),
                starts_at_ms,
                boost: queued.boost,
                tags: super::market::tags(party, queued, now),
                shielded_until_ms: queued.shielded_until.map(|until| until / 1_000),
                lined_up: queued.lined_up,
            }
        })
        .collect()
}

fn recap(party: &Party) -> Recap {
    let mut top: Vec<&fissa_core::Play> = party.plays.iter().collect();
    top.sort_by_key(|play| std::cmp::Reverse(play.score));
    Recap {
        tracks: party.plays.len(),
        people: party.members.len(),
        votes: party.votes_cast,
        top: top
            .into_iter()
            .take(3)
            .map(|play| Won {
                track: Shown::of(party, &play.track),
                score: play.score,
                added_by_name: play
                    .added_by
                    .as_ref()
                    .map(|by| name_of(party, by))
                    .unwrap_or_default(),
            })
            .collect(),
    }
}
