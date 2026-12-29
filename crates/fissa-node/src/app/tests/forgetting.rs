//! What a party held does not stay on a device without end.

use super::*;
use crate::node::tests::add;

/// An app that keeps what it has in a folder, and where to reach it.
fn app_in(folder: &Folder, secret: Option<[u8; 32]>, kept_for: Duration) -> (App, SocketAddr) {
    let (config, address) = on_this_machine();
    let app = App::start(Settings {
        secret,
        network_id: config.network_id,
        bind: config.bind,
        mdns: config.mdns,
        data: Some(folder.0.clone()),
        nearby: QUICK,
        kept_for,
    })
    .expect("the app starts");
    (app, address)
}

/// The parties a device holds entries of.
fn held(app: &App) -> Vec<Topic> {
    app.runtime
        .block_on(app.node.held())
        .expect("the store answers")
}

/// Whether some words are in the bytes of the files the store keeps.
fn in_the_store(folder: &Folder, words: &str) -> bool {
    ["fissa.sqlite", "fissa.sqlite-wal"].iter().any(|file| {
        std::fs::read(folder.0.join(file))
            .unwrap_or_default()
            .windows(words.len())
            .any(|window| window == words.as_bytes())
    })
}

#[test]
fn leaving_a_party_deletes_what_the_device_held_of_it() {
    let folder = Folder::new();
    let (host, host_at) = app();
    let (guest, guest_at) = app_in(&folder, None, KEPT_FOR);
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
    host.add(song("a")).expect("a track is added");
    guest.add(song("b")).expect("a track is added");
    for device in [&host, &guest] {
        eventually(device, "both see both tracks and each other", |view| {
            view.queue.len() == 2 && view.members.len() == 2
        });
    }
    assert_eq!(held(&guest), [invite.topic]);
    // What the party says is in the store while the guest is in it.
    let said = [
        "Mila's kitchen",
        "Mila",
        "Song a",
        "Song b",
        "https://i.scdn.co/image/large",
        "https://i.scdn.co/image/noor",
    ];
    for words in said {
        assert!(in_the_store(&folder, words), "{words} is in the store");
    }

    guest.leave(true);

    assert_eq!(held(&guest), [], "no entry of the party is left");
    assert_eq!(guest.view().invite, None);
    assert!(!folder.0.join("party").exists(), "nor the invite");
    for words in said {
        assert!(!in_the_store(&folder, words), "{words} is still there");
    }
    let kept = std::fs::read_to_string(folder.0.join("fissa.left")).expect("one line is kept");
    assert!(!kept.contains(&invite.topic.to_hex()), "{kept}");
    assert_eq!(
        host.view().queue.len(),
        2,
        "the party goes on for those who are in it"
    );
}

#[test]
fn the_recap_of_a_party_that_ended_stays_for_a_while_and_then_goes() {
    let folder = Folder::new();
    let (secret, before) = {
        let (app, _) = app_in(&folder, None, KEPT_FOR);
        app.set_profile("Mila", None).expect("a name is kept");
        app.host(Some("Mila's kitchen")).expect("the party starts");
        app.add(song("a")).expect("a track is added");
        app.end(Some(Ending::Now)).expect("the host ends it");
        (app.secret(), app.view())
    };
    assert!(before.over);
    assert_eq!(before.recap.people, 1);

    {
        let (app, _) = app_in(&folder, Some(secret), Duration::from_secs(3_600));
        let view = app.view();
        assert_eq!(view.invite, before.invite, "within the hour: still there");
        assert!(view.over);
        assert_eq!(view.recap, before.recap);
        assert!(in_the_store(&folder, "Mila's kitchen"));
    }

    std::thread::sleep(Duration::from_millis(50));
    let (app, _) = app_in(&folder, Some(secret), Duration::from_millis(10));
    assert_eq!(app.view().invite, None, "its time is over: gone");
    assert_eq!(held(&app), []);
    assert!(!folder.0.join("party").exists());
    for words in ["Mila's kitchen", "Song a"] {
        assert!(!in_the_store(&folder, words), "{words} is still there");
    }
    assert_eq!(
        app.view().profile.map(|profile| profile.name),
        Some("Mila".to_owned()),
        "the member's own name is not the party's"
    );
}

#[test]
fn a_party_nobody_ended_goes_too_when_nothing_happened_in_it_for_that_long() {
    let folder = Folder::new();
    let secret = {
        let (app, _) = app_in(&folder, None, KEPT_FOR);
        app.host(None).expect("the party starts");
        app.add(song("a")).expect("a track is added");
        assert!(!app.view().over);
        app.secret()
    };

    std::thread::sleep(Duration::from_millis(50));
    let (app, _) = app_in(&folder, Some(secret), Duration::from_millis(10));

    assert_eq!(app.view().invite, None);
    assert_eq!(held(&app), []);
}

#[test]
fn a_start_of_the_app_leaves_the_party_the_member_is_in_and_deletes_what_is_left_of_others() {
    let folder = Folder::new();
    let left_behind = Topic::from([9; 32]);
    let (secret, before) = {
        let (app, _) = app_in(&folder, None, KEPT_FOR);
        // What an app from before this rule left of a party it was in.
        app.runtime.block_on(async {
            let fissa = app
                .node
                .join(left_behind, app.me())
                .await
                .expect("the party is joined");
            fissa.act(add("left-behind")).await.expect("adds a track");
        });
        let invite = app.host(None).expect("the party starts");
        app.add(song("a")).expect("a track is added");
        let mut both = held(&app);
        both.sort_unstable_by_key(Topic::to_hex);
        let mut expected = [left_behind, invite.topic];
        expected.sort_unstable_by_key(Topic::to_hex);
        assert_eq!(both, expected);
        (app.secret(), app.view())
    };

    let (app, _) = app_in(&folder, Some(secret), KEPT_FOR);

    let after = app.view();
    assert_eq!(after.invite, before.invite, "still in the party");
    assert_eq!(after.queue[0].track, before.queue[0].track);
    let party: Invite = after
        .invite
        .expect("in a party")
        .parse()
        .expect("an invite");
    assert_eq!(held(&app), [party.topic], "only that party is left");
    app.vote("a", Vote::Up).expect("the device can still act");
}

#[test]
fn a_guest_who_left_and_comes_back_is_the_same_member_with_one_log() {
    let (host, guest) = host_and_guest();
    let invite: Invite = host
        .view()
        .invite
        .expect("in a party")
        .parse()
        .expect("an invite");
    host.add(song("a")).expect("a track is added");
    guest.add(song("b")).expect("a track is added");
    for device in [&host, &guest] {
        eventually(device, "both see both tracks", |view| view.queue.len() == 2);
    }
    guest.leave(true);
    eventually(&host, "the host sees them go", |view| {
        view.members.iter().any(|person| !person.here)
    });
    assert_eq!(held(&guest), []);

    guest.join(&invite).expect("the guest joins again");

    let back = eventually(&guest, "the guest is in the party again", |view| {
        view.queue.len() == 2 && view.members.iter().filter(|person| person.here).count() == 2
    });
    assert!(
        back.queue.iter().any(|waiting| waiting.added_by_me),
        "the track they added before came back: {:?}",
        back.queue
    );
    guest.add(song("c")).expect("the guest can act again");
    let seen = eventually(&host, "the host takes what the guest does now", |view| {
        view.queue.len() == 3 && view.members.iter().all(|person| person.here)
    });
    assert_eq!(seen.members.len(), 2, "one member, not two");
}

#[test]
fn joining_another_party_deletes_the_one_the_device_was_in() {
    let folder = Folder::new();
    let (app, _) = app_in(&folder, None, KEPT_FOR);
    let first = app.host(Some("The first one")).expect("the party starts");
    app.add(song("a")).expect("a track is added");
    assert_eq!(held(&app), [first.topic]);

    let second = app.host(Some("The second one")).expect("the party starts");

    assert_eq!(held(&app), [second.topic]);
    assert!(!in_the_store(&folder, "The first one"));
    assert!(in_the_store(&folder, "The second one"));
}

#[test]
fn a_device_that_waits_for_its_own_log_refuses_with_a_code_of_its_own() {
    let waiting = AppError::Node(node::Error::NotBack);

    assert_eq!(waiting.code(), "not-back-yet");
    assert_eq!(
        waiting.to_string(),
        "still getting back into the party: try again in a moment"
    );
    assert_eq!(AppError::Node(node::Error::Left).code(), "party-failed");
}
