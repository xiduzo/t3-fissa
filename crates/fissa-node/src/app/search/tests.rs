use std::net::SocketAddr;

use serde_json::json;
use tokio::runtime::Runtime;
use wiremock::matchers::{method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

use super::*;
use crate::app::radio::tests::connected;
use crate::app::tests::{app, eventually};
use crate::app::{App, Invite};
use crate::node::tests::on_this_machine;

/// A stand-in for Spotify that finds one track, named after the query.
/// The runtime is the one it answers on: keep it for as long as the server.
fn spotify() -> (Runtime, MockServer) {
    let runtime = Runtime::new().expect("a runtime");
    let server = runtime.block_on(async {
        let server = MockServer::start().await;
        for query in ["rick", "abba", "queen"] {
            Mock::given(method("GET"))
                .and(path("/search"))
                .and(query_param("q", query))
                .respond_with(ResponseTemplate::new(200).set_body_json(found_for(query)))
                .mount(&server)
                .await;
        }
        Mock::given(method("GET"))
            .and(path("/search"))
            .respond_with(ResponseTemplate::new(200).set_body_json(found_for("anything")))
            .mount(&server)
            .await;
        server
    });
    (runtime, server)
}

fn found_for(query: &str) -> serde_json::Value {
    json!({ "tracks": { "total": 1, "items": [{
        "id": format!("id-of-{query}"),
        "name": format!("Song for {query}"),
        "duration_ms": 213_573,
        "explicit": true,
        "artists": [{ "name": "Someone" }],
        "album": { "images": [{ "url": "https://i.scdn.co/image/large" }] },
    }] } })
}

/// The queries the stand-in was asked, in the order they came.
fn searched(spotify: &(Runtime, MockServer)) -> Vec<String> {
    let asked = spotify
        .0
        .block_on(spotify.1.received_requests())
        .expect("the server keeps what it was asked");
    asked
        .iter()
        .filter_map(|request| {
            request
                .url
                .query_pairs()
                .find(|(name, _)| name == "q")
                .map(|(_, query)| query.into_owned())
        })
        .collect()
}

fn meet(a: &(App, SocketAddr), b: &(App, SocketAddr)) {
    a.0.know(b.0.me(), [b.1]).expect("the address is known");
    b.0.know(a.0.me(), [a.1]).expect("the address is known");
}

/// A party of this many, each device knowing where the others are and
/// seeing them all. The first is the host.
fn party_of(many: usize) -> (Vec<(App, SocketAddr)>, Invite) {
    let devices: Vec<_> = (0..many).map(|_| app()).collect();
    for (at, device) in devices.iter().enumerate() {
        for other in &devices[at + 1..] {
            meet(device, other);
        }
    }
    let invite = devices[0].0.host(None).expect("the party starts");
    for (guest, _) in &devices[1..] {
        guest.join(&invite).expect("the guest joins");
    }
    for (device, _) in &devices {
        eventually(device, "everyone sees everyone", |view| {
            view.members.len() == many
        });
    }
    (devices, invite)
}

/// What a device did about the one ask it heard, once it has decided.
fn decided(app: &App) -> &'static str {
    let searches = Arc::clone(
        &locked(&app.joined)
            .as_ref()
            .expect("the device is in a party")
            .searches,
    );
    let gives_up = Instant::now() + Duration::from_secs(30);
    loop {
        let served = locked(&searches.shared.desk)
            .asks
            .values()
            .next()
            .map(|(served, _)| match served {
                Served::Working => "working",
                Served::Answered(_) => "answered",
                Served::Left => "left",
            });
        match served {
            Some("working") | None => {
                assert!(Instant::now() < gives_up, "the device never decided");
                std::thread::yield_now();
            }
            Some(decided) => return decided,
        }
    }
}

#[test]
fn a_guest_without_spotify_searches_through_the_host() {
    let (devices, _) = party_of(2);
    let (host, guest) = (&devices[0].0, &devices[1].0);
    let spotify = spotify();
    host.sign_in_at(&spotify.1.uri(), "token");

    let found = guest.search("rick").expect("the host answers");

    assert_eq!(
        found,
        vec![Track {
            id: TrackId("id-of-rick".to_owned()),
            name: "Song for rick".to_owned(),
            artists: vec!["Someone".to_owned()],
            duration_ms: 213_573,
            images: vec!["https://i.scdn.co/image/large".to_owned()],
            explicit: true,
        }]
    );
    assert_eq!(searched(&spotify), ["rick"], "searched once");
    assert_eq!(
        host.search("abba").expect("Spotify answers")[0].name,
        "Song for abba",
        "the host still searches by itself"
    );
    assert_eq!(
        guest.view().queue.len() + host.view().queue.len(),
        0,
        "a search adds nothing to the party"
    );
}

#[test]
fn a_guest_reached_only_over_a_link_searches_through_the_host() {
    // Neither device knows where the other is on a network.
    let (host, guest) = (Arc::new(app().0), Arc::new(app().0));
    let invite = host.host(None).expect("the party starts");
    guest.join(&invite).expect("the guest joins");
    let _air = connected(&guest, &host);
    for device in [&host, &guest] {
        eventually(device, "the two see each other", |view| {
            view.members.len() == 2
        });
    }
    let spotify = spotify();
    host.sign_in_at(&spotify.1.uri(), "token");

    let found = guest.search("rick").expect("the host answers");

    assert_eq!(found[0].name, "Song for rick");
    assert_eq!(searched(&spotify), ["rick"], "searched once");
}

#[test]
fn an_ask_goes_from_a_link_on_to_the_network_and_its_answer_comes_back() {
    // The guest reaches the one in the middle over a link, and that one
    // reaches the host over the network. Only the host has Spotify.
    let (host, middle) = (app(), app());
    meet(&host, &middle);
    let (host, middle) = (host.0, Arc::new(middle.0));
    let guest = Arc::new(app().0);
    let invite = host.host(None).expect("the party starts");
    middle.join(&invite).expect("the middle one joins");
    guest.join(&invite).expect("the guest joins");
    let _air = connected(&guest, &middle);
    for device in [&host, &*middle, &*guest] {
        eventually(device, "everyone sees everyone", |view| {
            view.members.len() == 3
        });
    }
    let spotify = spotify();
    host.sign_in_at(&spotify.1.uri(), "token");

    let found = guest.search("abba").expect("the host answers");

    assert_eq!(found[0].name, "Song for abba");
    assert_eq!(searched(&spotify), ["abba"], "searched once");
}

#[test]
fn another_member_answers_when_the_host_has_no_spotify() {
    let (devices, _) = party_of(3);
    let (member, guest) = (&devices[1].0, &devices[2].0);
    let spotify = spotify();
    member.sign_in_at(&spotify.1.uri(), "token");

    let found = guest.search("abba").expect("the member answers");

    assert_eq!(found[0].name, "Song for abba");
    assert_eq!(searched(&spotify), ["abba"]);
}

#[test]
fn only_one_member_searches_when_two_could() {
    let (devices, _) = party_of(3);
    let (host, member, guest) = (&devices[0].0, &devices[1].0, &devices[2].0);
    let (hosts, members) = (spotify(), spotify());
    host.sign_in_at(&hosts.1.uri(), "token");
    member.sign_in_at(&members.1.uri(), "token");

    guest.search("queen").expect("the host answers");

    assert_eq!(decided(member), "left", "the host had answered");
    assert_eq!(searched(&hosts), ["queen"]);
    assert_eq!(searched(&members), [] as [&str; 0]);
}

#[test]
fn a_device_that_is_not_in_the_party_gets_no_search() {
    let (devices, invite) = party_of(2);
    let (host, guest) = (&devices[0].0, &devices[1].0);
    let spotify = spotify();
    host.sign_in_at(&spotify.1.uri(), "token");

    // A device that knows the party and where its host is, and did not join.
    let runtime = Runtime::new().expect("a runtime");
    let key = SigningKey::generate();
    let (config, address) = on_this_machine();
    let (_outsider, handle) = runtime.block_on(async {
        let node = Node::start(key.clone(), config)
            .await
            .expect("the device starts");
        node.know(host.me(), [devices[0].1])
            .await
            .expect("the address is known");
        let handle = node
            .gossip(topic(&invite.topic))
            .await
            .expect("the device listens");
        (node, handle)
    });
    host.know(key.verifying_key(), [address])
        .expect("the address is known");
    let mut heard = handle.subscribe();

    // It asks until it hears the party answer the guest: by then the party
    // heard it too.
    let asks = runtime.spawn({
        let (key, party, handle) = (key.clone(), invite.topic, handle.clone());
        async move {
            loop {
                let ask = Said::Ask {
                    id: "theirs".to_owned(),
                    at: node::now(),
                    query: "queen".to_owned(),
                };
                let bytes = sealed(&key, &party, ask).expect("an ask fits");
                handle.publish(bytes).await.expect("the ask is sent");
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        }
    });
    let gives_up = Instant::now() + Duration::from_secs(30);
    let overheard = loop {
        guest.search("rick").expect("the host answers the guest");
        let said = runtime.block_on(async {
            tokio::time::timeout(Duration::from_millis(500), heard.next()).await
        });
        if let Ok(Some(Ok(bytes))) = said {
            if let Some((by, Said::Found { .. })) = opened(&invite.topic, &bytes) {
                break by;
            }
        }
        assert!(
            Instant::now() < gives_up,
            "the outsider never heard the party"
        );
    };
    asks.abort();
    guest.search("abba").expect("the host answers the guest");

    assert_eq!(overheard, host.me(), "the outsider is on the topic");
    let searched = searched(&spotify);
    assert!(searched.contains(&"rick".to_owned()), "{searched:?}");
    assert!(!searched.contains(&"queen".to_owned()), "{searched:?}");
}

#[test]
fn a_member_who_asks_too_much_is_told_to_slow_down() {
    let (devices, _) = party_of(2);
    let (host, guest) = (&devices[0].0, &devices[1].0);
    let spotify = spotify();
    host.sign_in_at(&spotify.1.uri(), "token");

    for ask in 0..ASKS {
        guest
            .search(&format!("song {ask}"))
            .expect("the host answers");
    }
    let refused = guest.search("one more");
    let again = guest.search("and another");

    assert!(
        matches!(refused, Err(AppError::SearchTooFast)),
        "{refused:?}"
    );
    assert_eq!(again.expect_err("still too fast").code(), "search-too-fast");
    let searched = searched(&spotify);
    assert_eq!(searched.len(), ASKS, "{searched:?}");
    assert_eq!(
        host.search("rick").expect("Spotify answers").len(),
        1,
        "the limit is on what a device does for others"
    );
}

#[test]
fn a_search_nobody_answers_says_so() {
    let (alone, _) = app();
    assert!(
        matches!(alone.search("rick"), Err(AppError::NotSignedIn)),
        "outside a party there is nobody to ask"
    );
    alone.host(None).expect("the party starts");
    assert!(
        matches!(alone.search("rick"), Err(AppError::NotSignedIn)),
        "alone in a party there is nobody to ask"
    );

    let (devices, _) = party_of(2);
    let asked = Instant::now();
    let unanswered = devices[1].0.search("rick");

    assert!(
        matches!(unanswered, Err(AppError::SearchUnanswered)),
        "{unanswered:?}"
    );
    assert_eq!(
        unanswered.expect_err("no answer").code(),
        "search-unanswered"
    );
    assert!(asked.elapsed() >= GIVE_UP_AFTER, "it waited for an answer");
}

fn an_answer(tracks: usize) -> Said {
    let track = Found {
        id: "4uLU6hMCjMI75M1A2tKUQC".to_owned(),
        name: "n".repeat(TRACK_LENGTH),
        artists: vec!["a".repeat(TRACK_LENGTH); MOST_ARTISTS],
        image: Some(format!("{COVERS}{}", "c".repeat(64))),
        duration_ms: 213_573,
        explicit: false,
    };
    Said::Found {
        id: "ask".to_owned(),
        at: 1,
        tracks: vec![track; tracks],
    }
}

#[test]
fn a_message_reads_back_with_who_signed_it() {
    let key = SigningKey::generate();
    let party = Topic::random();
    let ask = Said::Ask {
        id: "ask".to_owned(),
        at: 1,
        query: "never gonna".to_owned(),
    };

    let bytes = sealed(&key, &party, ask.clone()).expect("an ask fits");

    assert_eq!(opened(&party, &bytes), Some((key.verifying_key(), ask)));
}

#[test]
fn a_message_that_was_changed_or_signed_for_another_party_is_not_read() {
    let key = SigningKey::generate();
    let party = Topic::random();
    let bytes = sealed(&key, &party, an_answer(1)).expect("an answer fits");

    let mut changed = bytes.clone();
    *changed.last_mut().expect("a message") ^= 1;
    let mut by_another = bytes.clone();
    by_another[..KEY].copy_from_slice(SigningKey::generate().verifying_key().as_bytes());

    assert_eq!(opened(&party, &changed), None);
    assert_eq!(opened(&party, &by_another), None);
    assert_eq!(opened(&Topic::random(), &bytes), None);
    assert_eq!(opened(&party, &bytes[..KEY + SIGNATURE - 1]), None);
    assert!(opened(&party, &bytes).is_some());
}

#[test]
fn an_answer_too_long_to_send_goes_with_fewer_tracks() {
    let key = SigningKey::generate();
    let party = Topic::random();

    let bytes = sealed(&key, &party, an_answer(10)).expect("an answer fits");

    assert!(bytes.len() <= DEFAULT_MAX_MESSAGE_SIZE);
    let Some((_, Said::Found { tracks, .. })) = opened(&party, &bytes) else {
        panic!("an answer reads back");
    };
    assert!((1..10).contains(&tracks.len()), "{}", tracks.len());
}

#[test]
fn a_track_in_an_answer_is_cut_to_what_a_screen_shows() {
    let found = Found {
        id: "id".to_owned(),
        name: "n".repeat(TRACK_LENGTH + 50),
        artists: vec!["a".repeat(TRACK_LENGTH + 50); MOST_ARTISTS + 3],
        image: Some("https://elsewhere.example/cover.jpg".to_owned()),
        duration_ms: 1,
        explicit: true,
    }
    .fitted();

    assert_eq!(found.name.chars().count(), TRACK_LENGTH);
    assert_eq!(found.artists.len(), MOST_ARTISTS);
    assert_eq!(found.artists[0].chars().count(), TRACK_LENGTH);
    assert_eq!(found.image, None, "only Spotify's covers");
    assert!(found.explicit);
}
