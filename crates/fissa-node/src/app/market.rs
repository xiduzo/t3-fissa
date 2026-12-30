//! What the screens are given about duels and about spending points.
//!
//! The rules are in `fissa_core::duel` and `fissa_core::spend`. This turns
//! them into what a screen shows, and says what this member may buy now.

use fissa_core::{Duel, Party, Pinned, Purchase, Queued, Refusal, TrackId};
use p2panda_core::VerifyingKey;
use serde::{Deserialize, Serialize};

use super::view::{name_of, Shown};

/// How many accepted spends the feed shows.
const FEED: usize = 20;

/// What points buy, as the app names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Buy {
    Boost,
    CutTheLine,
    Duel,
    ExtraSpot,
    Shield,
}

impl Buy {
    const ALL: [Self; 5] = [
        Self::Boost,
        Self::CutTheLine,
        Self::Duel,
        Self::ExtraSpot,
        Self::Shield,
    ];

    /// The purchase for a track in a round. An extra spot is for no track.
    pub(super) fn of(self, round: u32, track: TrackId) -> Purchase {
        match self {
            Self::Boost => Purchase::Boost { track, round },
            Self::CutTheLine => Purchase::CutTheLine { track, round },
            Self::Duel => Purchase::Duel { track, round },
            Self::ExtraSpot => Purchase::ExtraSpot,
            Self::Shield => Purchase::Shield { track, round },
        }
    }

    const fn named(buys: &Purchase) -> Self {
        match buys {
            Purchase::Boost { .. } => Self::Boost,
            Purchase::CutTheLine { .. } => Self::CutTheLine,
            Purchase::Duel { .. } => Self::Duel,
            Purchase::ExtraSpot => Self::ExtraSpot,
            Purchase::Shield { .. } => Self::Shield,
        }
    }
}

/// What a row in the queue should show about a track.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Tag {
    /// Its owner paid to have it play next.
    CutTheLine,
    /// It won a duel and plays next.
    DuelWinner,
    /// Part of its score was bought. `Waiting::boost` says how much.
    Boosted,
    /// Its owner bought a duel for it that has not started.
    DuelCalled,
    /// It is in the duel that is open.
    InDuel,
    /// It cannot be voted out now.
    Shielded,
}

/// One side of a duel.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Contender {
    pub track: Shown,
    pub added_by_name: String,
    pub added_by_me: bool,
    /// While the duel is open: the picks so far. Once decided: the picks
    /// the player counted.
    pub votes: u32,
    /// Its share of the votes, 0 to 100. Both sides are 0 without votes,
    /// and otherwise add up to 100.
    pub percent: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DuelView {
    /// Names the duel: pass it to `duel_vote`.
    pub id: String,
    /// The track that was ahead in the queue.
    pub a: Contender,
    pub b: Contender,
    /// The player's clock, in milliseconds since 1970.
    pub opened_at_ms: u64,
    /// When the player stops counting, on its clock.
    pub closes_at_ms: u64,
    /// The member who bought the duel, if one did.
    pub called_by_name: Option<String>,
    /// The id of the track this member picked.
    pub my_pick: Option<String>,
    /// `false` while it takes votes.
    pub decided: bool,
    /// The id of the track that won. `None` while open, for a tie, and when
    /// a track left the queue before the end.
    pub winner: Option<String>,
    pub closed_at_ms: Option<u64>,
}

/// The duel that will open, for the banner.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DuelComing {
    /// How many more tracks start before it. 0: it opens in the last
    /// seconds of the track that plays now.
    pub after_tracks: u32,
    /// The member who bought it, if one did.
    pub called_by_name: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Duels {
    /// The duel that takes votes now.
    pub open: Option<DuelView>,
    /// The next one. `None` while one is open, while the party is ending,
    /// and when nobody bought one and the rules switch duels off or fewer
    /// than two tracks wait that could meet in one.
    pub coming: Option<DuelComing>,
    /// The latest duel that was decided.
    pub last: Option<DuelView>,
    /// How many duels in a row this member picked the winner of.
    pub streak: u32,
}

/// One thing points buy.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Offer {
    pub what: Buy,
    pub price: i64,
    /// This member can buy it now: for an extra spot at once, for the
    /// others for one of `tracks`.
    pub available: bool,
    /// The ids of this member's waiting tracks it can be bought for now.
    pub tracks: Vec<String>,
    /// Why not, when it is not available: an error code of `spend`.
    pub why_not: Option<String>,
    /// For `cut-used`: when this member may cut the line again, in
    /// milliseconds since 1970 on the player's clock.
    pub again_at_ms: Option<u64>,
}

/// A spend the player accepted, for the feed everyone sees.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpendView {
    /// Names the spend, so a screen can remember which ones it showed.
    pub id: String,
    pub by: String,
    pub by_name: String,
    pub by_me: bool,
    pub what: Buy,
    pub price: i64,
    /// The track it was for. `None` for an extra spot.
    pub track: Option<Shown>,
    /// The player's clock when it said yes, in milliseconds since 1970.
    pub at_ms: u64,
}

/// A spend of this member that the player has not answered.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Pending {
    pub id: String,
    pub what: Buy,
    pub price: i64,
    /// The id of the track it is for.
    pub track: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Shop {
    /// Everything points buy, in a fixed order.
    pub offers: Vec<Offer>,
    /// What members bought, newest first.
    pub spends: Vec<SpendView>,
    /// This member's spends that wait for the player. A spend the player
    /// refuses disappears from here without showing in `spends`.
    pub pending: Vec<Pending>,
}

/// Whether a member may buy something now, counting the points their
/// unanswered spends will cost.
pub(super) fn may_buy(
    party: &Party,
    member: &VerifyingKey,
    buys: &Purchase,
    now: u64,
) -> Result<(), Refusal> {
    party.may_buy(member, buys, now)?;
    let promised: i64 = party
        .unsettled
        .iter()
        .filter(|spend| spend.by == *member)
        .map(|spend| spend.buys.price())
        .sum();
    if party.balance(member) - promised < buys.price() {
        return Err(Refusal::NotEnoughPoints);
    }
    Ok(())
}

pub(super) fn tags(party: &Party, queued: &Queued, now: u64) -> Vec<Tag> {
    let in_duel = party
        .open_duel()
        .is_some_and(|duel| duel.a == queued.track || duel.b == queued.track);
    let pinned = queued.pinned.map(|pinned| match pinned {
        Pinned::CutTheLine => Tag::CutTheLine,
        Pinned::DuelWinner => Tag::DuelWinner,
    });
    let shielded = queued.shielded_until.is_some_and(|until| now < until);
    pinned
        .into_iter()
        .chain((queued.boost > 0).then_some(Tag::Boosted))
        .chain(queued.duel_called.then_some(Tag::DuelCalled))
        .chain(in_duel.then_some(Tag::InDuel))
        .chain(shielded.then_some(Tag::Shielded))
        .collect()
}

pub(super) fn duels(party: &Party, me: &VerifyingKey) -> Duels {
    Duels {
        open: party.open_duel().map(|duel| shown(party, duel, me)),
        coming: party.duel_due().map(|due| DuelComing {
            after_tracks: due.after_tracks,
            called_by_name: due.called_by.map(|by| name_of(party, &by)),
        }),
        last: party.last_duel().map(|duel| shown(party, duel, me)),
        streak: party.streak(me),
    }
}

fn shown(party: &Party, duel: &Duel, me: &VerifyingKey) -> DuelView {
    let (a_votes, b_votes) = duel
        .result
        .as_ref()
        .map_or_else(|| duel.votes(), |result| (result.a_votes, result.b_votes));
    let total = u64::from(a_votes) + u64::from(b_votes);
    // Rounded for `a`; `b` gets the rest, so the two add up to 100.
    let a_percent = (u64::from(a_votes) * 100 + total / 2)
        .checked_div(total)
        .and_then(|percent| u32::try_from(percent).ok());
    let contender = |track: &TrackId, votes: u32, percent: u32| {
        let added_by = added_by(party, track);
        Contender {
            track: Shown::of(party, track),
            added_by_name: added_by.map(|by| name_of(party, &by)).unwrap_or_default(),
            added_by_me: added_by == Some(*me),
            votes,
            percent,
        }
    };
    DuelView {
        id: duel.id.to_hex(),
        a: contender(&duel.a, a_votes, a_percent.unwrap_or(0)),
        b: contender(&duel.b, b_votes, a_percent.map_or(0, |a| 100 - a)),
        opened_at_ms: duel.opened_at / 1_000,
        closes_at_ms: duel.closes_at / 1_000,
        called_by_name: duel.called_by.map(|by| name_of(party, &by)),
        my_pick: duel.picks.get(me).map(|pick| pick.0.clone()),
        decided: duel.result.is_some(),
        winner: duel
            .result
            .as_ref()
            .and_then(|result| result.winner.as_ref())
            .map(|winner| winner.0.clone()),
        closed_at_ms: duel.result.as_ref().map(|result| result.closed_at / 1_000),
    }
}

/// Who a track belongs to: whoever has it in the queue, or whoever had it
/// when it last played.
fn added_by(party: &Party, track: &TrackId) -> Option<VerifyingKey> {
    let waiting = party
        .queue
        .iter()
        .find(|queued| queued.track == *track)
        .map(|queued| queued.added_by);
    waiting.or_else(|| {
        party
            .plays
            .iter()
            .rev()
            .find(|play| play.track == *track)
            .and_then(|play| play.added_by)
    })
}

pub(super) fn shop(party: &Party, me: &VerifyingKey, now: u64) -> Shop {
    let named = |track: &TrackId| Shown::of(party, track);
    Shop {
        offers: Buy::ALL
            .into_iter()
            .map(|what| offer(party, me, what, now))
            .collect(),
        spends: party
            .spent
            .iter()
            .rev()
            .take(FEED)
            .map(|spent| SpendView {
                id: spent.id.to_hex(),
                by: spent.by.to_hex(),
                by_name: name_of(party, &spent.by),
                by_me: spent.by == *me,
                what: Buy::named(&spent.buys),
                price: spent.buys.price(),
                track: spent.buys.track().map(|(track, _)| named(track)),
                at_ms: spent.settled_at / 1_000,
            })
            .collect(),
        pending: party
            .unsettled
            .iter()
            .filter(|spend| spend.by == *me)
            .map(|spend| Pending {
                id: spend.id.to_hex(),
                what: Buy::named(&spend.buys),
                price: spend.buys.price(),
                track: spend.buys.track().map(|(track, _)| track.0.clone()),
            })
            .collect(),
    }
}

fn offer(party: &Party, me: &VerifyingKey, what: Buy, now: u64) -> Offer {
    let price = what.of(0, TrackId(String::new())).price();
    let mut tracks = Vec::new();
    let mut refused = None;
    if what == Buy::ExtraSpot {
        refused = may_buy(party, me, &Purchase::ExtraSpot, now).err();
    } else {
        let mine = party.queue.iter().filter(|queued| queued.added_by == *me);
        for queued in mine {
            let buys = what.of(party.round(&queued.track), queued.track.clone());
            match may_buy(party, me, &buys, now) {
                Ok(()) => tracks.push(queued.track.0.clone()),
                Err(why) => refused = refused.or(Some(why)),
            }
        }
    }
    let available = match what {
        Buy::ExtraSpot => refused.is_none(),
        _ => !tracks.is_empty(),
    };
    // With no waiting track of one's own there is nothing to buy it for.
    let why_not = (!available).then(|| refused.map_or("no-track", |why| why.code()).to_owned());
    Offer {
        what,
        price,
        available,
        tracks,
        why_not,
        again_at_ms: match refused {
            Some(Refusal::CutUsed { again_at }) if !available => Some(again_at / 1_000),
            _ => None,
        },
    }
}

#[cfg(test)]
pub(super) mod tests;
