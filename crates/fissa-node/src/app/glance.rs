//! The party in one look, for the places outside the app: the Live Activity
//! of an iPhone and the notification of an Android phone.
//!
//! It holds what those show and nothing else, so it changes far less often
//! than the view. The native side reads it also while no screen is there.

use fissa_core::Party;
use p2panda_core::VerifyingKey;
use serde::Serialize;

use super::view::Shown;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Glance {
    /// `None` when this device is not in a party.
    pub party: Option<GlanceParty>,
    /// Moves when the Spotify tokens the app keeps are no longer the ones
    /// the node uses. See [`super::App::keys`].
    pub sign_in: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GlanceParty {
    pub name: String,
    /// How many members are here.
    pub people: usize,
    pub over: bool,
    /// `None` when nothing plays.
    pub playing: Option<GlancePlaying>,
    pub next: Option<GlanceTrack>,
    /// How many tracks wait.
    pub waiting: usize,
    pub i_am_the_player: bool,
    /// Until when the music goes on without the player's phone, in
    /// milliseconds since 1970: what plays now, and after it what its
    /// speaker already holds.
    pub music_until_ms: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GlanceTrack {
    pub id: String,
    pub name: String,
    pub artists: Vec<String>,
    pub image: Option<String>,
    pub explicit: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GlancePlaying {
    #[serde(flatten)]
    pub track: GlanceTrack,
    pub started_at_ms: u64,
    pub ends_at_ms: u64,
}

impl From<Shown> for GlanceTrack {
    fn from(track: Shown) -> Self {
        Self {
            id: track.id,
            name: track.name,
            artists: track.artists,
            image: track.image,
            explicit: track.explicit,
        }
    }
}

pub(super) fn of(party: &Party, me: &VerifyingKey, now: u64) -> GlanceParty {
    GlanceParty {
        name: party.rules.name.clone(),
        people: party.members.iter().filter(|member| member.here).count(),
        over: party.over(now),
        playing: party.on_air(now).map(|heard| GlancePlaying {
            track: Shown::of(party, &heard.track).into(),
            started_at_ms: heard.started_at / 1_000,
            ends_at_ms: heard.ends_at() / 1_000,
        }),
        next: party
            .still_waiting(now)
            .next()
            .map(|queued| Shown::of(party, &queued.track).into()),
        waiting: party.still_waiting(now).count(),
        i_am_the_player: party
            .player
            .as_ref()
            .is_some_and(|player| player.member == *me),
        music_until_ms: party.music_until(now).map(|until| until / 1_000),
    }
}
