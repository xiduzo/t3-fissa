use std::future::Future;

use fissa_core::{Rules, TrackId, Vote};

use super::*;
use crate::app::tests::{eventually, host_and_guest, song};
use crate::app::{App, AppError, View};
use crate::player::{self, Speaker};
use crate::spotify;

/// A speaker that plays nothing. Every track is as long as it says.
struct Quiet {
    duration_ms: u32,
}

impl Speaker for Quiet {
    fn duration_ms(&self, _: &TrackId) -> impl Future<Output = Result<u32, spotify::Error>> + Send {
        std::future::ready(Ok(self.duration_ms))
    }

    fn play(&self, _: &TrackId) -> impl Future<Output = Result<(), spotify::Error>> + Send {
        std::future::ready(Ok(()))
    }

    fn pause(&self) -> impl Future<Output = Result<(), spotify::Error>> + Send {
        std::future::ready(Ok(()))
    }

    /// Nothing is ever on, so no track is lined up: the loop starts each
    /// one itself.
    fn heard(
        &self,
    ) -> impl Future<Output = Result<Option<fissa_core::Heard>, spotify::Error>> + Send {
        std::future::ready(Ok(None))
    }

    fn queue(&self, _: &TrackId) -> impl Future<Output = Result<(), spotify::Error>> + Send {
        std::future::ready(Ok(()))
    }

    fn next(&self) -> impl Future<Output = Result<(), spotify::Error>> + Send {
        std::future::ready(Ok(()))
    }
}

/// Makes this app the party's player, with tracks of one length.
pub(in crate::app) fn plays(app: &App, duration_ms: u32) {
    let fissa = app.fissa().expect("the app is in a party");
    let away = app.away.subscribe();
    app.runtime.spawn(async move {
        let Err(_stopped) = player::run(&fissa, &Quiet { duration_ms }, true, away).await;
    });
}

/// A party where the host plays "first" and two tracks wait: the guest's
/// "guests" ahead of the host's "hosts".
fn a_party_that_plays(duration_ms: u32) -> (App, App) {
    let (host, guest) = host_and_guest();
    host.add(song("first")).expect("a track is added");
    plays(&host, duration_ms);
    eventually(&guest, "the first track plays", |view| {
        view.now_playing.is_some()
    });
    guest.add(song("guests")).expect("a track is added");
    eventually(&host, "the host sees the guest's track", |view| {
        view.queue.len() == 1
    });
    host.add(song("hosts")).expect("a track is added");
    eventually(&guest, "the guest sees both tracks", |view| {
        order(view) == ["guests", "hosts"]
    });
    (host, guest)
}

fn order(view: &View) -> Vec<&str> {
    view.queue
        .iter()
        .map(|waiting| waiting.track.id.as_str())
        .collect()
}

fn offer(view: &View, what: Buy) -> &Offer {
    view.shop
        .offers
        .iter()
        .find(|offer| offer.what == what)
        .expect("every purchase is on offer")
}

fn code<T: std::fmt::Debug>(refused: Result<T, AppError>) -> &'static str {
    refused.expect_err("this is refused").code()
}

const LONG: u32 = 180_000;

#[test]
fn the_shop_lists_what_points_buy_and_for_which_of_my_tracks() {
    let (host, guest) = a_party_that_plays(LONG);

    let view = guest.view();

    let prices: Vec<(Buy, i64)> = view
        .shop
        .offers
        .iter()
        .map(|offer| (offer.what, offer.price))
        .collect();
    assert_eq!(
        prices,
        [
            (Buy::Boost, 10),
            (Buy::CutTheLine, 40),
            (Buy::Duel, 25),
            (Buy::ExtraSpot, 15),
            (Buy::Shield, 20),
        ]
    );
    assert_eq!(offer(&view, Buy::Boost).tracks, ["guests"]);
    assert!(offer(&view, Buy::Duel).available);
    assert!(offer(&view, Buy::ExtraSpot).available);
    let hosts = host.view();
    let duel = offer(&hosts, Buy::Duel);
    assert_eq!(
        (duel.available, duel.why_not.as_deref()),
        (false, Some("nothing-after")),
        "the host's track is the last in the queue"
    );
}

#[test]
fn a_spend_that_cannot_work_is_refused_before_it_is_sent() {
    let (host, guest) = host_and_guest();
    host.add(song("hosts")).expect("a track is added");
    guest.add(song("guests")).expect("a track is added");
    for (app, who) in [(&guest, "the guest"), (&host, "the host")] {
        eventually(app, &format!("{who} sees both tracks"), |view| {
            view.queue.len() == 2
        });
    }

    assert_eq!(code(guest.spend(Buy::Boost, None)), "no-track");
    assert_eq!(
        code(guest.spend(Buy::Boost, Some("hosts"))),
        "not-your-track"
    );
    assert_eq!(code(guest.spend(Buy::Boost, Some("gone"))), "not-queued");
    assert_eq!(
        code(guest.spend(Buy::Duel, Some("guests"))),
        "nothing-after",
        "the guest's track is the last in the queue"
    );
    assert_eq!(
        code(host.spend(Buy::Duel, Some("hosts"))),
        "duel-too-late",
        "nothing plays"
    );
    assert_eq!(code(guest.duel_vote("no duel", "guests")), "duel-closed");
}

#[test]
fn points_promised_to_one_spend_cannot_be_spent_again() {
    let (_host, guest) = host_and_guest();
    guest.add(song("guests")).expect("a track is added");

    guest
        .spend(Buy::CutTheLine, Some("guests"))
        .expect("the spend is sent");

    let view = guest.view();
    assert_eq!(view.points, 50, "nobody plays, so nobody said yes");
    assert_eq!(view.shop.pending.len(), 1);
    assert_eq!(
        (view.shop.pending[0].what, view.shop.pending[0].price),
        (Buy::CutTheLine, 40)
    );
    assert_eq!(view.shop.pending[0].track.as_deref(), Some("guests"));
    assert_eq!(
        code(guest.spend(Buy::Shield, Some("guests"))),
        "not-enough-points"
    );
    let shield = offer(&view, Buy::Shield);
    assert_eq!(shield.why_not.as_deref(), Some("not-enough-points"));
    assert!(offer(&view, Buy::Boost).available, "ten points are left");
}

#[test]
fn a_boost_lifts_a_track_and_everyone_sees_who_paid() {
    let (host, guest) = a_party_that_plays(LONG);
    host.vote("guests", Vote::Up).expect("a vote is cast");
    host.spend(Buy::Boost, Some("hosts"))
        .expect("the spend is sent");

    let view = eventually(&guest, "the boost counts", |view| {
        order(view) == ["hosts", "guests"]
    });

    let boosted = &view.queue[0];
    assert_eq!((boosted.score, boosted.boost), (3, 3));
    assert_eq!(boosted.tags, [Tag::Boosted]);
    let spend = &view.shop.spends[0];
    assert_eq!(
        (spend.by_name.as_str(), spend.what, spend.price, spend.by_me),
        ("Mila", Buy::Boost, 10, false)
    );
    assert_eq!(
        spend.track.as_ref().map(|track| track.id.as_str()),
        Some("hosts")
    );
    assert_eq!(view.members[0].points, 40);
    let hosts = eventually(&host, "the spend is answered", |view| {
        view.shop.pending.is_empty()
    });
    assert_eq!(hosts.points, 40);
}

#[test]
fn a_member_cuts_the_line_once_an_hour() {
    let (host, guest) = a_party_that_plays(LONG);
    host.spend(Buy::CutTheLine, Some("hosts"))
        .expect("the spend is sent");

    let view = eventually(&guest, "the host's track is first", |view| {
        order(view) == ["hosts", "guests"]
    });
    assert_eq!(view.queue[0].tags, [Tag::CutTheLine]);

    host.add(song("another")).expect("a track is added");
    let hosts = eventually(&host, "the points are gone", |view| view.points == 10);
    let cut = offer(&hosts, Buy::CutTheLine);
    assert_eq!(
        (cut.available, cut.why_not.as_deref()),
        (false, Some("cut-used"))
    );
    assert!(cut.again_at_ms.is_some());
    assert_eq!(
        code(host.spend(Buy::CutTheLine, Some("another"))),
        "cut-used"
    );
}

#[test]
fn an_extra_spot_lets_a_member_add_one_more() {
    let (host, guest) = host_and_guest();
    host.set_rules(Rules {
        spots_per_hour: 1,
        ..Rules::default()
    })
    .expect("the host sets the rules");
    host.add(song("first")).expect("a track is added");
    plays(&host, LONG);
    eventually(&guest, "the guest sees the rules", |view| {
        view.spots.limit == 1 && view.now_playing.is_some()
    });
    guest.add(song("one")).expect("the first spot");
    assert_eq!(code(guest.add(song("two"))), "out-of-spots");

    guest
        .spend(Buy::ExtraSpot, None)
        .expect("the spend is sent");
    let view = eventually(&guest, "the spot is bought", |view| view.spots.limit == 2);

    assert_eq!(view.points, 35);
    guest.add(song("two")).expect("the bought spot");
}

#[test]
fn a_shield_keeps_a_track_from_being_voted_out() {
    let (host, guest) = host_and_guest();
    host.set_rules(Rules {
        skip_at: -1,
        ..Rules::default()
    })
    .expect("the host sets the rules");
    host.add(song("first")).expect("a track is added");
    plays(&host, LONG);
    eventually(&guest, "the first track plays", |view| {
        view.now_playing.is_some()
    });
    guest.add(song("shielded")).expect("a track is added");
    guest
        .spend(Buy::Shield, Some("shielded"))
        .expect("the spend is sent");
    let view = eventually(&host, "the shield is up", |view| {
        view.queue
            .first()
            .is_some_and(|waiting| waiting.tags == [Tag::Shielded])
    });
    assert!(view.queue[0].shielded_until_ms.is_some());
    guest.add(song("open")).expect("a track is added");
    eventually(&host, "the host sees both tracks", |view| {
        view.queue.len() == 2
    });

    // The shielded track is ahead, so the player looks at it first.
    host.vote("shielded", Vote::Down).expect("a vote is cast");
    host.vote("open", Vote::Down).expect("a vote is cast");

    let view = eventually(&guest, "the open track is voted out", |view| {
        view.voted_out.len() == 1
    });
    assert_eq!(view.voted_out[0].track.id, "open");
    assert_eq!(order(&view), ["shielded"]);
    assert_eq!(view.queue[0].score, -1);
}

#[test]
fn a_member_calls_a_duel_for_their_track() {
    let (host, guest) = a_party_that_plays(20_000);

    guest
        .spend(Buy::Duel, Some("guests"))
        .expect("the spend is sent");

    let view = eventually(&host, "the duel is open", |view| view.duels.open.is_some());
    let duel = view.duels.open.expect("a duel is open");
    assert_eq!(duel.called_by_name.as_deref(), Some("Noor"));
    assert_eq!(
        (duel.a.track.id.as_str(), duel.b.track.id.as_str()),
        ("guests", "hosts")
    );
    assert_eq!(
        (duel.a.added_by_name.as_str(), duel.b.added_by_me),
        ("Noor", true)
    );
    // The player reads the clock for the end of the duel. The entry gets
    // its time a moment later, from a second look at the clock.
    let open_for = duel.closes_at_ms - duel.opened_at_ms;
    assert!(
        (9_000..=10_000).contains(&open_for),
        "the duel is open for {open_for} ms"
    );
    assert!(!duel.decided);
    assert_eq!(view.duels.coming, None);
    assert_eq!(view.members[1].points, 25);
    assert_eq!(view.queue[0].tags, [Tag::InDuel]);
}

#[test]
fn a_duel_by_the_rules_decides_what_plays_next() {
    let (host, guest) = host_and_guest();
    host.set_rules(Rules {
        duel_every: Some(1),
        ..Rules::default()
    })
    .expect("the host sets the rules");
    guest.add(song("a")).expect("a track is added");
    eventually(&host, "the host sees the guest's track", |view| {
        view.queue.len() == 1
    });
    host.add(song("b")).expect("a track is added");
    host.add(song("first")).expect("a track is added");
    host.vote("first", Vote::Up).expect("a vote is cast");
    let view = eventually(&guest, "the guest sees the queue and the rules", |view| {
        order(view) == ["first", "a", "b"] && view.duels.coming.is_some()
    });
    assert_eq!(view.duels.coming.map(|coming| coming.after_tracks), Some(1));

    // Fourteen seconds: enough for a duel of ten in the first track.
    plays(&host, 14_000);
    let view = eventually(&guest, "the duel is open", |view| view.duels.open.is_some());
    let duel = view.duels.open.expect("a duel is open");
    assert_eq!(
        (duel.a.track.id.as_str(), duel.b.track.id.as_str()),
        ("a", "b")
    );
    assert_eq!(code(guest.duel_vote(&duel.id, "first")), "not-in-the-duel");
    guest.duel_vote(&duel.id, "a").expect("a pick is made");
    guest.duel_vote(&duel.id, "b").expect("the pick is changed");
    host.duel_vote(&duel.id, "b").expect("a pick is made");

    let view = eventually(&guest, "both picks are in", |view| {
        view.duels
            .open
            .as_ref()
            .is_some_and(|duel| duel.b.votes == 2)
    });
    let open = view.duels.open.expect("the duel is still open");
    assert_eq!(open.my_pick.as_deref(), Some("b"));
    assert_eq!((open.a.percent, open.b.percent), (0, 100));

    let view = eventually(&guest, "the duel is decided", |view| {
        view.duels.last.is_some() && order(view) == ["b", "a"]
    });
    let last = view.duels.last.expect("a duel was decided");
    assert_eq!(last.winner.as_deref(), Some("b"));
    assert_eq!((last.a.votes, last.b.votes), (0, 2));
    assert!(last.decided && last.closed_at_ms.is_some());
    assert_eq!(view.duels.streak, 1);
    assert_eq!(view.queue[0].tags, [Tag::DuelWinner]);
    assert_eq!(code(guest.duel_vote(&last.id, "a")), "duel-closed");

    eventually(&host, "the winner plays next", |view| {
        view.now_playing
            .as_ref()
            .is_some_and(|playing| playing.track.id == "b")
    });
}
