use std::time::{Duration, Instant};

use super::*;
use crate::node::tests::{on_this_machine, Folder};

/// An app on this machine, and where to reach it.
fn app() -> (App, SocketAddr) {
    let (config, address) = on_this_machine();
    let app = App::start(Settings {
        secret: None,
        network_id: config.network_id,
        bind: config.bind,
        mdns: config.mdns,
        data: None,
    })
    .expect("the app starts");
    (app, address)
}

fn song(id: &str) -> Track {
    Track {
        id: TrackId(id.to_owned()),
        name: format!("Song {id}"),
        artists: vec!["Someone".to_owned()],
        duration_ms: 180_000,
        images: vec!["https://i.scdn.co/image/large".to_owned()],
    }
}

/// Polls as the app does: fetch a view when the version has moved.
fn eventually(app: &App, what: &str, looks_right: impl Fn(&View) -> bool) -> View {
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
    for wrong in [
        "",
        "fissa1",
        "fissa2-00-00",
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
    let invite = app.host().expect("the party starts");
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
    let invite = host.host().expect("the party starts");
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
    app.host().expect("the party starts");
    app.add(song("a")).expect("a track is added");

    let json = serde_json::to_value(app.view()).expect("a view is JSON");

    assert_eq!(json["queue"][0]["track"]["durationMs"], 180_000);
    assert_eq!(json["queue"][0]["addedByMe"], true);
    assert_eq!(json["queue"][0]["myVote"], serde_json::Value::Null);
    assert_eq!(json["iAmThePlayer"], false);
    assert_eq!(json["nowPlaying"], serde_json::Value::Null);
}

#[test]
fn the_version_never_goes_back() {
    let (app, _) = app();
    let mut seen = vec![app.version()];

    app.host().expect("the party starts");
    seen.push(app.version());
    app.add(song("a")).expect("a track is added");
    seen.push(app.version());
    app.leave();
    seen.push(app.version());
    app.host().expect("another party starts");
    seen.push(app.version());

    assert!(seen.windows(2).all(|pair| pair[0] < pair[1]), "{seen:?}");
}

#[test]
fn signing_in_to_search_does_not_make_a_device_the_player() {
    let (app, _) = app();
    app.host().expect("the party starts");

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
        })
        .expect("the app starts")
    };

    let (secret, before) = {
        let app = start(None);
        app.host().expect("the party starts");
        app.add(song("a")).expect("a track is added");
        (app.secret(), app.view())
    };

    let app = start(Some(secret));
    let after = app.view();
    assert_eq!(after.me, before.me);
    assert_eq!(after.invite, before.invite, "back in the party");
    assert_eq!(after.queue, before.queue);
    app.vote("a", Vote::Up).expect("the device can still act");

    app.leave();
    drop(app);
    assert_eq!(
        start(Some(secret)).view().invite,
        None,
        "leaving is remembered too"
    );
}
