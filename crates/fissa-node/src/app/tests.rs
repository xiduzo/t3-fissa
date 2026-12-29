use std::time::{Duration, Instant};

use super::*;
use crate::node::tests::{on_this_machine, Folder};

mod forgetting;

/// Beacons fast enough for a test to wait for a party to appear and to be
/// forgotten.
pub(super) const QUICK: Timing = Timing {
    every: Duration::from_millis(100),
    forget_after: Duration::from_millis(1_500),
};

/// An app on this machine, and where to reach it.
pub(super) fn app() -> (App, SocketAddr) {
    let (config, address) = on_this_machine();
    let app = App::start(Settings {
        secret: None,
        network_id: config.network_id,
        bind: config.bind,
        mdns: config.mdns,
        data: None,
        nearby: QUICK,
        kept_for: KEPT_FOR,
    })
    .expect("the app starts");
    (app, address)
}

pub(super) fn song(id: &str) -> Track {
    Track {
        id: TrackId(id.to_owned()),
        name: format!("Song {id}"),
        artists: vec!["Someone".to_owned()],
        duration_ms: 180_000,
        images: vec!["https://i.scdn.co/image/large".to_owned()],
        explicit: false,
    }
}

/// Polls as the app does: fetch a view when the version has moved.
pub(super) fn eventually(app: &App, what: &str, looks_right: impl Fn(&View) -> bool) -> View {
    let gives_up = Instant::now() + Duration::from_secs(30);
    let mut seen = None;
    loop {
        let version = app.version();
        if seen != Some(version) {
            seen = Some(version);
            let view = app.view();
            if looks_right(&view) {
                return view;
            }
        }
        assert!(Instant::now() < gives_up, "still not true: {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn an_invite_reads_back_as_it_was_written() {
    let invite = Invite {
        topic: Topic::from([4; 32]),
        owner: SigningKey::generate().verifying_key(),
    };

    let text = invite.to_string();

    assert_eq!(text.parse::<Invite>().expect("an invite"), invite);
    assert!(text.starts_with(&format!("fissa{PROTOCOL}-")), "{text}");
    for wrong in [
        "",
        "fissa1",
        "fissa1-00-00",
        "fissa-00-00",
        "fissax-00-00",
        "fissa+1-00-00",
        "fissa99999999999999999999-00-00",
        &format!("{text}-more"),
        "hello",
    ] {
        assert!(
            matches!(wrong.parse::<Invite>(), Err(AppError::BadInvite)),
            "{wrong}"
        );
    }
}

#[test]
fn an_invite_with_another_protocol_number_says_who_has_to_update() {
    let invite = Invite {
        topic: Topic::from([4; 32]),
        owner: SigningKey::generate().verifying_key(),
    };
    let text = invite.to_string();
    let party = text
        .strip_prefix(&format!("fissa{PROTOCOL}-"))
        .expect("an invite starts with the protocol number");
    let (newer, older) = (PROTOCOL + 1, PROTOCOL - 1);

    let refused = format!("fissa{newer}-{party}").parse::<Invite>();
    assert!(matches!(refused, Err(AppError::NewerParty)), "{refused:?}");
    // What follows the number is that protocol's to write.
    let refused = format!("fissa{newer}-a-shape-this-app-never-saw").parse::<Invite>();
    assert!(matches!(refused, Err(AppError::NewerParty)), "{refused:?}");
    let refused = format!(" fissa{older}-{party}").parse::<Invite>();
    assert!(matches!(refused, Err(AppError::OlderParty)), "{refused:?}");

    assert_eq!(AppError::NewerParty.code(), "party-is-newer");
    assert_eq!(AppError::OlderParty.code(), "party-is-older");
}

#[test]
fn outside_a_party_there_is_nothing_to_do() {
    let (app, _) = app();

    let view = app.view();

    assert_eq!(view.invite, None);
    assert!(matches!(app.add(song("a")), Err(AppError::NotInAParty)));
    assert!(matches!(app.search("anything"), Err(AppError::NotSignedIn)));
}

#[test]
fn a_host_sees_what_they_add_and_how_they_voted() {
    let (app, _) = app();
    let invite = app.host(None).expect("the party starts");
    let before = app.version();

    app.add(song("a")).expect("a track is added");
    app.vote("a", Vote::Up).expect("a vote is cast");

    assert!(app.version() > before, "the app is told to look again");
    let view = app.view();
    assert_eq!(view.invite, Some(invite.to_string()));
    assert!(view.is_host);
    assert_eq!(view.points, 50, "a vote for your own track earns nothing");
    let [waiting] = view.queue.as_slice() else {
        panic!("one track waits: {:?}", view.queue);
    };
    assert_eq!(waiting.track.name, "Song a");
    assert_eq!(
        waiting.track.image.as_deref(),
        Some("https://i.scdn.co/image/large")
    );
    assert!(waiting.added_by_me);
    assert_eq!((waiting.score, waiting.my_vote), (1, Some(Vote::Up)));
}

#[test]
fn a_guest_joins_by_invite_and_their_vote_reaches_the_host() {
    let (host, host_at) = app();
    let (guest, guest_at) = app();
    let invite = host.host(None).expect("the party starts");
    host.add(song("a")).expect("a track is added");
    host.know(guest.me(), [guest_at])
        .expect("the address is known");
    guest
        .know(host.me(), [host_at])
        .expect("the address is known");

    let read: Invite = invite
        .to_string()
        .parse()
        .expect("the guest reads the invite");
    guest.join(&read).expect("the guest joins");
    let at_guest = eventually(&guest, "the guest sees the queue", |view| {
        view.queue.len() == 1
    });
    assert!(!at_guest.is_host);
    assert_eq!(at_guest.queue[0].track.name, "Song a", "without Spotify");
    guest.vote("a", Vote::Up).expect("the guest votes");

    let at_host = eventually(&host, "the host sees the vote", |view| {
        view.queue.first().is_some_and(|waiting| waiting.score == 1)
    });
    assert_eq!(at_host.points, 51, "the host earned the guest's vote");
    assert_eq!(at_host.queue[0].my_vote, None);
}

#[test]
fn the_view_is_what_the_app_reads() {
    let (app, _) = app();
    app.host(None).expect("the party starts");
    app.add(song("a")).expect("a track is added");

    let json = serde_json::to_value(app.view()).expect("a view is JSON");

    assert_eq!(json["queue"][0]["track"]["durationMs"], 180_000);
    assert_eq!(json["queue"][0]["addedByMe"], true);
    assert_eq!(json["queue"][0]["myVote"], serde_json::Value::Null);
    assert_eq!(json["queue"][0]["linedUp"], false);
    assert_eq!(json["iAmThePlayer"], false);
    assert_eq!(json["nowPlaying"], serde_json::Value::Null);
}

#[test]
fn the_version_never_goes_back() {
    let (app, _) = app();
    let mut seen = vec![app.version()];

    app.host(None).expect("the party starts");
    seen.push(app.version());
    app.add(song("a")).expect("a track is added");
    seen.push(app.version());
    app.leave(true);
    seen.push(app.version());
    app.host(None).expect("another party starts");
    seen.push(app.version());

    assert!(seen.windows(2).all(|pair| pair[0] < pair[1]), "{seen:?}");
}

#[test]
fn signing_in_to_search_does_not_make_a_device_the_player() {
    let (app, _) = app();
    app.host(None).expect("the party starts");

    app.sign_in("a-token", None, None);
    let view = app.view();
    assert!(view.signed_in && !view.may_play);

    app.sign_in("a-token", None, Some(true));
    assert!(app.view().may_play);
    app.sign_in("a-newer-token", None, None);
    assert!(app.view().may_play, "a refresh keeps the choice");
    app.sign_in("a-newer-token", None, Some(false));
    assert!(!app.view().may_play);
}

#[test]
fn an_app_that_restarts_is_still_the_same_member_in_the_same_party() {
    let folder = Folder::new();
    let start = |secret| {
        let (config, _) = on_this_machine();
        App::start(Settings {
            secret,
            network_id: config.network_id,
            bind: config.bind,
            mdns: config.mdns,
            data: Some(folder.0.clone()),
            nearby: QUICK,
            kept_for: KEPT_FOR,
        })
        .expect("the app starts")
    };

    let (secret, before) = {
        let app = start(None);
        app.host(None).expect("the party starts");
        app.add(song("a")).expect("a track is added");
        (app.secret(), app.view())
    };

    let app = start(Some(secret));
    let after = app.view();
    assert_eq!(after.me, before.me);
    assert_eq!(after.invite, before.invite, "back in the party");
    assert_eq!(after.queue[0].track, before.queue[0].track);
    app.vote("a", Vote::Up).expect("the device can still act");

    app.leave(true);
    drop(app);
    assert_eq!(
        start(Some(secret)).view().invite,
        None,
        "leaving is remembered too"
    );

    // The app was updated while the device was in a party, and the update
    // raised the protocol number.
    let kept = before.invite.expect("the device was in a party");
    let party = kept
        .strip_prefix(&format!("fissa{PROTOCOL}-"))
        .expect("an invite starts with the protocol number");
    std::fs::write(
        folder.0.join("party"),
        format!("fissa{}-{party}", PROTOCOL - 1),
    )
    .expect("the folder is there");
    assert_eq!(
        start(Some(secret)).view().invite,
        None,
        "a party of another protocol is left behind"
    );
}

#[test]
fn an_explicit_track_is_marked_wherever_the_view_shows_it() {
    let (app, _) = app();
    app.host(None).expect("the party starts");
    app.set_rules(Rules {
        explicit: true,
        ..Rules::default()
    })
    .expect("the host allows explicit tracks");
    for (id, explicit) in [("first", true), ("a", true), ("b", false)] {
        app.add(Track {
            explicit,
            ..song(id)
        })
        .expect("a track is added");
    }
    let fissa = app.fissa().expect("the host is in the party");
    for action in [
        Action::ClaimPlayer { term: 1 },
        Action::TrackStarted {
            track: TrackId("first".to_owned()),
            term: 1,
            duration_ms: 180_000,
            progress_ms: 0,
        },
    ] {
        app.act(&fissa, action).expect("the player writes it");
    }

    let json = serde_json::to_value(app.view()).expect("a view is JSON");

    assert_eq!(json["nowPlaying"]["track"]["explicit"], true);
    assert_eq!(json["queue"][0]["track"]["explicit"], true);
    assert_eq!(json["queue"][1]["track"]["explicit"], false);
    assert_eq!(json["recap"]["top"][0]["track"]["explicit"], true);
}

/// A host and a guest in one party, who know where the other is.
pub(super) fn host_and_guest() -> (App, App) {
    let (host, host_at) = app();
    let (guest, guest_at) = app();
    host.set_profile("Mila", None).expect("a name is kept");
    guest
        .set_profile("Noor", Some("https://i.scdn.co/image/noor".to_owned()))
        .expect("a name is kept");
    let invite = host.host(Some("Mila's kitchen")).expect("the party starts");
    host.know(guest.me(), [guest_at])
        .expect("the address is known");
    guest
        .know(host.me(), [host_at])
        .expect("the address is known");
    guest.join(&invite).expect("the guest joins");
    eventually(&host, "the host sees the guest", |view| {
        view.members.len() == 2
    });
    eventually(&guest, "the guest sees the party's name", |view| {
        view.name == "Mila's kitchen" && view.members.len() == 2
    });
    (host, guest)
}

#[test]
fn everyone_sees_who_is_here_and_who_hosts() {
    let (host, guest) = host_and_guest();

    let view = guest.view();

    assert_eq!(view.name, "Mila's kitchen");
    let host_shown = view.host.expect("a party has a host");
    assert_eq!(
        (host_shown.name.as_str(), host_shown.is_me),
        ("Mila", false)
    );
    let names: Vec<&str> = view
        .members
        .iter()
        .map(|person| person.name.as_str())
        .collect();
    assert_eq!(names, ["Mila", "Noor"]);
    let me = &view.members[1];
    assert!(me.is_me && me.here && !me.is_host);
    assert_eq!(me.image.as_deref(), Some("https://i.scdn.co/image/noor"));
    assert_eq!(
        view.profile.map(|profile| profile.name),
        Some("Noor".to_owned())
    );
    assert!(host.view().is_host);
}

#[test]
fn a_track_says_who_added_it_and_when_it_starts() {
    let (host, guest) = host_and_guest();
    guest.add(song("a")).expect("a track is added");
    guest.add(song("b")).expect("a track is added");

    let view = eventually(&host, "the host sees both tracks", |view| {
        view.queue.len() == 2
    });

    assert_eq!(view.queue[0].added_by_name, "Noor");
    assert!(!view.queue[0].added_by_me);
    assert_eq!(
        view.queue[1].starts_at_ms - view.queue[0].starts_at_ms,
        180_000,
        "the second starts when the first is over"
    );
    assert_eq!(view.members[1].tracks, 2);
}

#[test]
fn only_the_host_sets_the_rules_and_the_rules_bind_the_guests() {
    let (host, guest) = host_and_guest();
    let rules = |spots_per_hour| Rules {
        name: "Balcony".to_owned(),
        spots_per_hour,
        ..Rules::default()
    };
    assert!(matches!(
        guest.set_rules(rules(9)),
        Err(AppError::NotTheHost)
    ));
    assert!(matches!(guest.skip(), Err(AppError::NothingPlaying)));
    assert!(matches!(
        guest.end(Some(Ending::Now)),
        Err(AppError::NotTheHost)
    ));

    host.set_rules(rules(1)).expect("the host sets the rules");
    eventually(&guest, "the guest sees the rules", |view| {
        view.rules
            .as_ref()
            .is_some_and(|rules| rules.spots_per_hour == 1)
    });

    guest.add(song("a")).expect("the first spot");
    let refused = guest.add(song("b"));
    assert!(
        matches!(
            refused,
            Err(AppError::OutOfSpots {
                frees_at_ms: Some(_)
            })
        ),
        "{refused:?}"
    );
    assert_eq!(guest.view().spots.used, 1);
    assert!(matches!(guest.add(song("a")), Err(AppError::AlreadyQueued)));
    let explicit = Track {
        explicit: true,
        ..song("c")
    };
    assert!(matches!(host.add(explicit), Err(AppError::Explicit)));
    host.add(song("d")).expect("a track is added");
    host.add(song("e"))
        .expect("the host fills the queue past the limit");
}

#[test]
fn a_track_is_taken_back_by_whoever_added_it_or_by_the_host() {
    let (host, guest) = host_and_guest();
    guest.add(song("mine")).expect("a track is added");
    guest.add(song("other")).expect("a track is added");
    host.add(song("hosts")).expect("a track is added");
    eventually(&host, "the host sees the tracks", |view| {
        view.queue.len() == 3
    });
    eventually(&guest, "the guest sees the tracks", |view| {
        view.queue.len() == 3
    });

    assert!(matches!(
        guest.take_back("hosts"),
        Err(AppError::NotTheHost)
    ));
    assert!(matches!(guest.take_back("gone"), Err(AppError::NotQueued)));
    guest.take_back("mine").expect("their own track");
    host.take_back("other").expect("the host may");

    let view = eventually(&guest, "one track is left", |view| view.queue.len() == 1);
    assert_eq!(view.queue[0].track.id, "hosts");
}

#[test]
fn the_host_hands_the_party_over() {
    let (host, guest) = host_and_guest();
    assert!(matches!(
        host.hand_over("nobody"),
        Err(AppError::NotAMember)
    ));

    host.hand_over(&guest.me().to_hex()).expect("handed over");

    let view = eventually(&guest, "the guest is the host", |view| view.is_host);
    assert_eq!(
        view.handed_over.map(|hand_over| hand_over.by_name),
        Some("Mila".to_owned())
    );
    assert!(!host.view().is_host);
    assert!(matches!(
        host.end(Some(Ending::Now)),
        Err(AppError::NotTheHost)
    ));
    guest.end(Some(Ending::Now)).expect("the new host ends it");
    let view = eventually(&host, "the party is over", |view| view.over);
    assert_eq!(view.ending, Some(EndingView::Now));
    assert!(matches!(host.add(song("late")), Err(AppError::Closing)));
}

#[test]
fn a_removed_guest_and_their_tracks_are_gone() {
    let (host, guest) = host_and_guest();
    guest.add(song("a")).expect("a track is added");
    eventually(&host, "the host sees the track", |view| {
        view.queue.len() == 1
    });

    host.remove(&guest.me().to_hex()).expect("removed");

    let view = host.view();
    assert_eq!(view.queue, []);
    assert_eq!(view.members.len(), 1);
}

#[test]
fn a_guest_who_goes_home_says_so() {
    let (host, guest) = host_and_guest();
    guest.add(song("a")).expect("a track is added");
    eventually(&host, "the host sees the track", |view| {
        view.queue.len() == 1
    });

    guest.leave(false);

    let view = eventually(&host, "the host sees them go", |view| {
        view.members.iter().any(|person| !person.here)
    });
    assert_eq!(view.queue, [], "their tracks went with them");
    assert_eq!(view.recap.people, 2, "they were still at the party");
}

#[test]
fn a_name_is_kept_across_a_restart() {
    let folder = Folder::new();
    let start = || {
        let (config, _) = on_this_machine();
        App::start(Settings {
            secret: None,
            network_id: config.network_id,
            bind: config.bind,
            mdns: config.mdns,
            data: Some(folder.0.clone()),
            nearby: QUICK,
            kept_for: KEPT_FOR,
        })
        .expect("the app starts")
    };

    start()
        .set_profile("  Sander  ", None)
        .expect("a name is kept");

    assert_eq!(
        start().view().profile,
        Some(Profile {
            name: "Sander".to_owned(),
            image: None
        })
    );
}

#[test]
fn a_screen_can_show_that_the_next_track_is_fixed() {
    let (app, _) = app();
    app.host(None).expect("the party starts");
    for id in ["first", "a", "b"] {
        app.add(song(id)).expect("a track is added");
    }
    // What this device's player loop writes near the end of a track.
    let fissa = app.fissa().expect("the host is in the party");
    for action in [
        Action::ClaimPlayer { term: 1 },
        Action::TrackStarted {
            track: TrackId("first".to_owned()),
            term: 1,
            duration_ms: 180_000,
            progress_ms: 0,
        },
        Action::TrackLinedUp {
            track: TrackId("a".to_owned()),
            term: 1,
            duration_ms: 180_000,
        },
    ] {
        app.act(&fissa, action).expect("the player writes it");
    }
    app.vote("b", Vote::Up).expect("a vote is cast");

    let view = app.view();

    let shown: Vec<(&str, bool, i64)> = view
        .queue
        .iter()
        .map(|waiting| (waiting.track.id.as_str(), waiting.lined_up, waiting.score))
        .collect();
    assert_eq!(shown, [("a", true, 0), ("b", false, 1)]);
    let refused = app.spend(Buy::Boost, Some("a"));
    assert!(
        matches!(&refused, Err(error) if error.code() == "lined-up"),
        "{refused:?}"
    );
}
