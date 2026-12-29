use std::net::SocketAddr;
use std::time::Duration;

use fissa_core::{Action, Ending, Rules, TrackId, PROTOCOL};
use p2panda_core::SigningKey;
use p2panda_net::iroh_endpoint::IrohConfig;

use super::*;
use crate::app::tests::{app, eventually, song, QUICK};
use crate::app::{Settings, KEPT_FOR};
use crate::node::tests::{device, on_this_machine};
use crate::spotify::Track;

/// Beacons at a test's pace, but a memory so long that a party only leaves
/// the list when a device says it is over.
const NEVER_FORGETS: Timing = Timing {
    every: Duration::from_millis(100),
    forget_after: Duration::from_secs(600),
};

fn app_with(nearby: Timing) -> (App, SocketAddr) {
    let (config, address) = on_this_machine();
    let app = App::start(Settings {
        secret: None,
        network_id: config.network_id,
        bind: config.bind,
        mdns: config.mdns,
        data: None,
        nearby,
        kept_for: KEPT_FOR,
    })
    .expect("the app starts");
    (app, address)
}

fn meet(a: &(App, SocketAddr), b: &(App, SocketAddr)) {
    a.0.know(b.0.me(), [b.1]).expect("the address is known");
    b.0.know(a.0.me(), [a.1]).expect("the address is known");
}

/// Mila hosts "Mila's kitchen" with one track waiting.
fn kitchen(host: &App) -> Invite {
    host.set_profile("Mila", None).expect("a name is kept");
    let invite = host.host(Some("Mila's kitchen")).expect("the party starts");
    host.add(song("a")).expect("a track is added");
    invite
}

fn sees_the_kitchen(view: &crate::app::View) -> bool {
    view.nearby
        .first()
        .is_some_and(|party| party.name == "Mila's kitchen")
}

/// A phone that left the room stays in the address book, and p2panda's
/// discovery goes through those it cannot reach before the one that just
/// arrived. Two devices that find each other must not wait in that line: not
/// to see the party, and not to join it.
#[test]
fn devices_that_just_found_each_other_do_not_wait_for_those_that_left() {
    let (host, guest) = (app(), app());
    kitchen(&host.0);
    for _ in 0..8 {
        let gone = app();
        for stays in [&host, &guest] {
            stays
                .0
                .know(gone.0.me(), [gone.1])
                .expect("the address is known");
        }
        drop(gone);
    }
    // Long enough for discovery to be busy with them.
    std::thread::sleep(Duration::from_secs(4));

    // Each one's room finder sees the other.
    meet(&host, &guest);
    let told = Instant::now();
    eventually(&guest.0, "the guest hears of the party", sees_the_kitchen);

    let waited = told.elapsed();
    assert!(
        waited < Duration::from_secs(5),
        "the guest waited {waited:?} behind devices that are gone"
    );

    // And the party it then joins is there as fast: the queue, and the host
    // seeing the guest.
    let invite: Invite = guest.0.view().nearby[0]
        .invite
        .parse()
        .expect("the beacon carries an invite");
    guest.0.join(&invite).expect("the guest joins");
    let joined = Instant::now();
    eventually(&guest.0, "the guest has the queue", |view| {
        view.queue.len() == 1
    });
    eventually(&host.0, "the host sees the guest", |view| {
        view.members.len() == 2
    });

    let waited = joined.elapsed();
    assert!(
        waited < Duration::from_secs(5),
        "joining took {waited:?} behind devices that are gone"
    );
}

#[test]
fn a_device_finds_a_party_on_its_network_and_joins_it_with_no_invite() {
    let (host, guest) = (app(), app());
    meet(&host, &guest);
    let invite = kitchen(&host.0);
    // The host's phone plays the track, as its player loop would.
    let fissa = host.0.fissa().expect("the host is in the party");
    for action in [
        Action::ClaimPlayer { term: 1 },
        Action::TrackStarted {
            track: TrackId("a".to_owned()),
            term: 1,
            duration_ms: 180_000,
            progress_ms: 0,
        },
    ] {
        host.0.act(&fissa, action).expect("the player writes it");
    }

    let view = eventually(&guest.0, "the guest hears of the party", |view| {
        sees_the_kitchen(view) && view.nearby[0].now_playing.is_some()
    });

    assert_eq!(view.invite, None, "the guest is in no party");
    let [found] = view.nearby.as_slice() else {
        panic!("one party is nearby: {:?}", view.nearby);
    };
    assert_eq!(found.invite, invite.to_string());
    assert_eq!(found.host_name, "Mila");
    assert_eq!(found.people, 1);
    let playing = found.now_playing.as_ref().expect("a track plays");
    assert_eq!(playing.name, "Song a");
    assert_eq!(
        playing.image.as_deref(),
        Some("https://i.scdn.co/image/large")
    );

    let read: Invite = found.invite.parse().expect("the beacon carries an invite");
    guest.0.join(&read).expect("the guest joins");
    let view = eventually(&guest.0, "the guest is in the party", |view| {
        view.members.len() == 2 && view.now_playing.is_some()
    });
    assert_eq!(view.name, "Mila's kitchen");
    assert_eq!(view.nearby, [], "a device does not list the party it is in");
    assert_eq!(host.0.view().nearby, [], "nor does the host list its own");
    assert!(
        host.0.lobby.shared.heard().is_empty(),
        "a device does not hear its own beacons, so a guest that announces \
         a party does not take its own beacon for someone else's"
    );
}

#[test]
fn the_people_count_follows_the_party() {
    let (host, guest, watcher) = (app(), app(), app());
    meet(&host, &guest);
    meet(&host, &watcher);
    let invite = kitchen(&host.0);
    eventually(&watcher.0, "the watcher hears of the party", |view| {
        sees_the_kitchen(view) && view.nearby[0].people == 1
    });

    guest.0.join(&invite).expect("the guest joins");

    eventually(&watcher.0, "the watcher sees two people", |view| {
        sees_the_kitchen(view) && view.nearby[0].people == 2
    });
}

#[test]
fn a_party_that_ends_leaves_the_list_at_once() {
    let (host, guest) = (app_with(NEVER_FORGETS), app_with(NEVER_FORGETS));
    meet(&host, &guest);
    kitchen(&host.0);
    eventually(&guest.0, "the guest hears of the party", sees_the_kitchen);

    host.0.end(Some(Ending::Now)).expect("the host ends it");

    eventually(&guest.0, "the party is off the list", |view| {
        view.nearby.is_empty()
    });
}

#[test]
fn a_party_is_back_on_the_list_when_its_ending_is_called_off() {
    let (host, guest) = (app_with(NEVER_FORGETS), app_with(NEVER_FORGETS));
    meet(&host, &guest);
    kitchen(&host.0);
    host.0.end(Some(Ending::Now)).expect("the host ends it");
    // Long enough for a beacon of the party to have come, were one sent.
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(
        guest.0.view().nearby,
        [],
        "a party that is over says nothing"
    );

    host.0.end(None).expect("the host calls it off");

    eventually(&guest.0, "the guest hears of the party", sees_the_kitchen);
}

#[test]
fn a_host_who_goes_home_alone_takes_the_party_off_the_list() {
    let (host, guest) = (app_with(NEVER_FORGETS), app_with(NEVER_FORGETS));
    meet(&host, &guest);
    kitchen(&host.0);
    eventually(&guest.0, "the guest hears of the party", sees_the_kitchen);

    host.0.leave(true);

    eventually(&guest.0, "the party is off the list", |view| {
        view.nearby.is_empty()
    });
}

#[test]
fn a_party_stays_on_the_list_for_as_long_as_it_is_announced() {
    let (host, guest) = (app(), app());
    meet(&host, &guest);
    kitchen(&host.0);
    eventually(&guest.0, "the guest hears of the party", sees_the_kitchen);

    // Each look is well within what a device remembers, and together they
    // take three times that long.
    for _ in 0..30 {
        std::thread::sleep(QUICK.forget_after / 10);
        assert!(sees_the_kitchen(&guest.0.view()), "the party went quiet");
    }
}

#[test]
fn a_party_whose_devices_vanish_is_forgotten() {
    let (host, guest) = (app(), app());
    meet(&host, &guest);
    kitchen(&host.0);
    eventually(&guest.0, "the guest hears of the party", sees_the_kitchen);
    let before = guest.0.version();

    drop(host);

    eventually(&guest.0, "the party is forgotten", |view| {
        view.nearby.is_empty()
    });
    assert!(
        guest.0.version() > before,
        "the screen is told to look again"
    );
}

#[test]
fn a_guest_announces_the_party_when_the_host_is_gone() {
    let (host, guest, watcher) = (app(), app(), app());
    meet(&host, &guest);
    meet(&guest, &watcher);
    let invite = kitchen(&host.0);
    guest.0.join(&invite).expect("the guest joins");
    eventually(&guest.0, "the guest is in the party", |view| {
        view.members.len() == 2
    });
    eventually(
        &watcher.0,
        "the watcher hears of the party",
        sees_the_kitchen,
    );

    drop(host);
    // Longer than a device remembers a party: what the watcher lists after
    // this, it heard from the guest.
    std::thread::sleep(QUICK.forget_after + QUICK.every * 4);

    let view = eventually(&watcher.0, "the party is still findable", sees_the_kitchen);
    assert_eq!(view.nearby[0].invite, invite.to_string());
}

#[test]
fn two_devices_on_one_network_need_no_address_to_hear_of_a_party() {
    // A network of its own, so a real Fissa on this Wi-Fi is not in the test.
    let network_id = *Hash::digest(format!("nearby test {}", node::now())).as_bytes();
    let on_the_network = || {
        App::start(Settings {
            secret: None,
            network_id,
            bind: IrohConfig::default(),
            mdns: true,
            data: None,
            nearby: QUICK,
            kept_for: KEPT_FOR,
        })
        .expect("the app starts")
    };
    let (host, guest) = (on_the_network(), on_the_network());
    let invite = kitchen(&host);

    let view = eventually(
        &guest,
        "the guest hears of the party by itself",
        sees_the_kitchen,
    );

    assert_eq!(view.nearby[0].invite, invite.to_string());
    let read: Invite = view.nearby[0].invite.parse().expect("an invite");
    guest.join(&read).expect("the guest joins");
    eventually(&guest, "the guest sees the queue", |view| {
        view.queue.len() == 1
    });
}

fn invite(number: u8) -> String {
    Invite {
        topic: Topic::from([number; 32]),
        owner: SigningKey::from_bytes(&[number; 32]).verifying_key(),
    }
    .to_string()
}

fn said(invite: String) -> Said {
    Said {
        invite,
        name: "A party".to_owned(),
        host_name: "Someone".to_owned(),
        people: 3,
        now_playing: None,
    }
}

/// The device that says the beacons a test makes up.
fn sender() -> VerifyingKey {
    SigningKey::from_bytes(&[7; 32]).verifying_key()
}

fn here(said: Said) -> Vec<u8> {
    serde_json::to_vec(&Beacon::here(said, &sender())).expect("a beacon is JSON")
}

/// The invite of a party with another protocol number, as far as this app
/// reads it: the number, and something after it.
fn invite_of(protocol: u32) -> String {
    format!("fissa{protocol}-whatever-that-protocol-writes")
}

#[test]
fn a_beacon_always_fits_in_one_message() {
    // Every character at its longest in JSON: six bytes.
    let long = |length: usize| "\u{1}".repeat(length);
    let party = fitted(Said {
        name: long(1_000),
        host_name: long(1_000),
        now_playing: Some(NearbyTrack {
            name: long(1_000),
            artists: vec![long(1_000); 50],
            image: Some(format!(
                "{COVERS}{}",
                "a".repeat(COVER_LENGTH - COVERS.len())
            )),
            explicit: true,
        }),
        ..said(invite(1))
    });
    assert_eq!(party.name.chars().count(), NAME_LENGTH);
    let track = party.now_playing.as_ref().expect("a track");
    assert_eq!(track.artists.len(), MOST_ARTISTS);
    assert!(track.image.is_some());

    let bytes = Beacon::here(party.clone(), &sender())
        .bytes()
        .expect("it is sent");

    assert!(bytes.len() <= DEFAULT_MAX_MESSAGE_SIZE);
    let Ok(Beacon::Here { party: sent, .. }) = serde_json::from_slice(&bytes) else {
        panic!("a beacon");
    };
    assert_eq!(sent.now_playing, None, "too long with its track");
    assert_eq!(
        sent,
        Said {
            now_playing: None,
            ..party
        }
    );

    let usual = said(invite(1));
    let bytes = Beacon::here(usual.clone(), &sender())
        .bytes()
        .expect("it is sent");
    assert!(matches!(
        serde_json::from_slice(&bytes),
        Ok(Beacon::Here { party, .. }) if party == usual
    ));
}

async fn lobby() -> (Node, Lobby, Arc<AtomicU64>) {
    let (node, _) = device().await;
    let changed = Arc::<AtomicU64>::default();
    let lobby = Lobby::start(&node, &[9; 32], NEVER_FORGETS, Arc::clone(&changed))
        .await
        .expect("the lobby opens");
    (node, lobby, changed)
}

#[tokio::test(flavor = "multi_thread")]
async fn what_is_not_a_beacon_is_not_heard() {
    let (_node, lobby, changed) = lobby().await;

    lobby.shared.hear(b"hello");
    lobby.shared.hear(br#"{"say":"dance"}"#);
    lobby
        .shared
        .hear(&here(said("fissa1-not-an-invite".to_owned())));

    assert_eq!(lobby.list(None), []);
    assert_eq!(changed.load(Ordering::Relaxed), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_beacon_is_believed_only_as_far_as_a_screen_can_show_it() {
    let (_node, lobby, _) = lobby().await;
    let long = "x".repeat(5_000);
    let cover = |image: &str| NearbyTrack {
        name: long.clone(),
        artists: vec![long.clone(); 50],
        image: Some(image.to_owned()),
        explicit: false,
    };

    lobby.shared.hear(&here(Said {
        name: long.clone(),
        host_name: long.clone(),
        now_playing: Some(cover("https://evil.example/track.png")),
        ..said(invite(1))
    }));
    lobby.shared.hear(&here(Said {
        now_playing: Some(cover("https://i.scdn.co/image/abc")),
        ..said(invite(2))
    }));

    let list = lobby.list(None);
    let [real, forged] = list.as_slice() else {
        panic!("two parties: {list:?}");
    };
    assert_eq!(forged.name.len(), NAME_LENGTH);
    assert_eq!(forged.host_name.len(), NAME_LENGTH);
    let track = forged.now_playing.as_ref().expect("a track");
    assert_eq!(
        (track.name.len(), track.artists.len()),
        (TRACK_LENGTH, MOST_ARTISTS)
    );
    assert_eq!(track.image, None, "not Spotify's image host");
    let real = real.now_playing.as_ref().expect("a track");
    assert_eq!(real.image.as_deref(), Some("https://i.scdn.co/image/abc"));
}

#[tokio::test(flavor = "multi_thread")]
async fn the_list_has_a_fixed_size_and_the_fullest_party_comes_first() {
    let (_node, lobby, changed) = lobby().await;

    for number in 1..=100 {
        lobby.shared.hear(&here(Said {
            people: u32::from(number),
            ..said(invite(number))
        }));
    }

    let list = lobby.list(None);
    assert_eq!(list.len(), MOST_PARTIES);
    assert_eq!(list[0].people, 32, "the fullest of the ones that fit");
    assert_eq!(lobby.list(Some(&invite(32))).len(), MOST_PARTIES - 1);

    let before = changed.load(Ordering::Relaxed);
    lobby.shared.hear(&here(Said {
        people: 32,
        ..said(invite(32))
    }));
    assert_eq!(
        changed.load(Ordering::Relaxed),
        before,
        "the same beacon again is no news"
    );
    let over = Beacon::over(&invite(32)).bytes().expect("it is sent");
    lobby.shared.hear(&over);
    assert_eq!(lobby.list(None).len(), MOST_PARTIES - 1);
    assert!(changed.load(Ordering::Relaxed) > before);
}

/// The starter of a party went home and the party goes on. The invite names
/// the starter, so a device that joins from the list has to reach another
/// member.
#[test]
fn a_party_whose_starter_went_home_is_joined_without_waiting_for_them() {
    let (host, guest, late) = (app(), app(), app());
    meet(&host, &guest);
    let invite = kitchen(&host.0);
    guest.0.join(&invite).expect("the guest joins");
    eventually(&guest.0, "the guest is in the party", |view| {
        view.members.len() == 2 && view.queue.len() == 1
    });
    // The late one's room finder saw the starter before it left, and others
    // who left since.
    late.0
        .know(host.0.me(), [host.1])
        .expect("the address is known");
    drop(host);
    for _ in 0..8 {
        let gone = app();
        for stays in [&guest, &late] {
            stays
                .0
                .know(gone.0.me(), [gone.1])
                .expect("the address is known");
        }
        drop(gone);
    }
    std::thread::sleep(Duration::from_secs(4));

    meet(&guest, &late);
    let view = eventually(&late.0, "the late one hears of the party", sees_the_kitchen);
    let read: Invite = view.nearby[0].invite.parse().expect("an invite");
    late.0.join(&read).expect("the late one joins");
    let joined = Instant::now();
    eventually(&late.0, "the late one has the queue", |view| {
        view.queue.len() == 1
    });

    let waited = joined.elapsed();
    assert!(
        waited < Duration::from_secs(5),
        "joining took {waited:?} with the starter gone"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_beacon_carries_the_protocol_number_and_who_said_it() {
    let (_node, lobby, _) = lobby().await;
    let party = Said {
        now_playing: Some(NearbyTrack {
            name: "Song".to_owned(),
            artists: vec!["Someone".to_owned()],
            image: None,
            explicit: true,
        }),
        ..said(invite(1))
    };

    let bytes = Beacon::here(party, &sender()).bytes().expect("it is sent");
    lobby.shared.hear(&bytes);

    let sent: serde_json::Value = serde_json::from_slice(&bytes).expect("a beacon is JSON");
    let number = format!("fissa{PROTOCOL}-");
    assert!(
        sent["party"]["invite"]
            .as_str()
            .is_some_and(|invite| invite.starts_with(&number)),
        "{sent}"
    );
    assert_eq!(sent["from"], sender().to_hex());
    let list = lobby.list(None);
    let [heard] = list.as_slice() else {
        panic!("one party: {list:?}");
    };
    assert_eq!(heard.protocol, Protocol::Same);
    assert_eq!(heard.invite, invite(1));
    assert!(heard
        .now_playing
        .as_ref()
        .is_some_and(|track| track.explicit));
    assert_eq!(lobby.announcer(&invite(1)), Some(sender()));
    assert_eq!(lobby.announcer(&invite(2)), None, "nobody announced it");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_beacon_says_as_little_as_an_invite_and_is_still_heard() {
    let (_node, lobby, _) = lobby().await;
    // A track from before a beacon said whether it is explicit, and a field
    // that a later app added.
    let beacon = serde_json::json!({
        "say": "here",
        "at": 1,
        "mood": "loud",
        "party": {
            "invite": invite(1),
            "nowPlaying": { "name": "Song", "artists": [], "image": null },
        },
    });

    lobby.shared.hear(beacon.to_string().as_bytes());

    let list = lobby.list(None);
    let [heard] = list.as_slice() else {
        panic!("one party: {list:?}");
    };
    assert_eq!((heard.name.as_str(), heard.people), ("", 0));
    let track = heard.now_playing.as_ref().expect("a track");
    assert!(!track.explicit, "not explicit unless the beacon says so");
    assert_eq!(lobby.announcer(&invite(1)), None, "it named no sender");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_party_with_another_protocol_number_is_listed_and_says_who_has_to_update() {
    let (_node, lobby, _) = lobby().await;
    let (newer, older) = (invite_of(PROTOCOL + 1), invite_of(PROTOCOL - 1));

    lobby.shared.hear(&here(Said {
        people: 1,
        ..said(invite(1))
    }));
    // As a later protocol may say it: with only the invite.
    let bare = serde_json::json!({ "say": "here", "at": 1, "party": { "invite": newer } });
    lobby.shared.hear(bare.to_string().as_bytes());
    lobby.shared.hear(&here(Said {
        people: 9,
        ..said(format!("  {older} "))
    }));
    lobby
        .shared
        .hear(&here(said(format!("{newer}{}", "x".repeat(INVITE_LENGTH)))));

    let list = lobby.list(None);
    let shown: Vec<(&str, Protocol)> = list
        .iter()
        .map(|party| (party.invite.as_str(), party.protocol))
        .collect();
    assert_eq!(
        shown,
        [
            (invite(1).as_str(), Protocol::Same),
            (older.as_str(), Protocol::Older),
            (newer.as_str(), Protocol::Newer),
        ],
        "the party that can be joined comes first, then the fullest"
    );
    assert!(matches!(newer.parse::<Invite>(), Err(AppError::NewerParty)));
    assert!(matches!(older.parse::<Invite>(), Err(AppError::OlderParty)));

    let over = Beacon::over(&older).bytes().expect("it is sent");
    lobby.shared.hear(&over);
    assert_eq!(lobby.list(None).len(), 2, "it can still say it is over");
}

#[test]
fn the_app_shows_a_party_it_cannot_join_and_the_node_refuses_to_join_it() {
    let (app, _) = app();
    let newer = invite_of(PROTOCOL + 1);

    app.lobby.shared.hear(&here(said(newer.clone())));

    let view = serde_json::to_value(app.view()).expect("a view is JSON");
    assert_eq!(view["nearby"][0]["invite"], newer);
    assert_eq!(view["nearby"][0]["protocol"], "newer");
    let refused = newer.parse::<Invite>().expect_err("not this protocol");
    assert_eq!(refused.code(), "party-is-newer");
    let refused = invite_of(PROTOCOL - 1)
        .parse::<Invite>()
        .expect_err("not this protocol");
    assert_eq!(refused.code(), "party-is-older");
    assert_eq!(app.view().invite, None);
}

/// Every version of the app has to hear every other one, or none could say
/// who has to update. When this fails, the lobby moved: apps from before
/// the change no longer see parties of apps from after it, nor the other
/// way round.
#[test]
fn the_lobby_is_the_same_for_every_protocol_number() {
    let network_id = Settings::for_the_app(None).network_id;

    assert_eq!(
        topic(&network_id).to_hex(),
        "2861d1aa1c5d3b5f48d10b9ed4e14c583c01cef65d3e95ccbfaaf55bececd28a"
    );
}

#[test]
fn a_beacon_says_that_the_track_that_plays_is_explicit() {
    let (host, guest) = (app(), app());
    meet(&host, &guest);
    host.0.host(Some("Late")).expect("the party starts");
    host.0
        .set_rules(Rules {
            name: "Late".to_owned(),
            explicit: true,
            ..Rules::default()
        })
        .expect("the host allows explicit tracks");
    host.0
        .add(Track {
            explicit: true,
            ..song("a")
        })
        .expect("a track is added");
    let fissa = host.0.fissa().expect("the host is in the party");
    for action in [
        Action::ClaimPlayer { term: 1 },
        Action::TrackStarted {
            track: TrackId("a".to_owned()),
            term: 1,
            duration_ms: 180_000,
            progress_ms: 0,
        },
    ] {
        host.0.act(&fissa, action).expect("the player writes it");
    }

    let view = eventually(&guest.0, "the guest hears what plays", |view| {
        view.nearby
            .first()
            .is_some_and(|party| party.now_playing.is_some())
    });

    let json = serde_json::to_value(&view).expect("a view is JSON");
    assert_eq!(json["nearby"][0]["nowPlaying"]["explicit"], true);
    assert_eq!(json["nearby"][0]["protocol"], "same");
}
