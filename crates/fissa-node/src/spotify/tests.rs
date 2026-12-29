use serde_json::json;
use wiremock::matchers::{
    bearer_token, body_json, body_string, header, method, path, query_param, query_param_is_missing,
};
use wiremock::{Mock, MockServer, ResponseTemplate};

use super::*;

const SONG: &str = "4uLU6hMCjMI75M1A2tKUQC";

fn song() -> TrackId {
    TrackId(SONG.to_owned())
}

/// A stand-in for Spotify and a client that talks to it.
async fn spotify() -> (MockServer, Spotify) {
    let server = MockServer::start().await;
    let client = Spotify::at(server.uri(), "token");
    (server, client)
}

fn track_json() -> serde_json::Value {
    json!({
        "id": SONG,
        "name": "Never Gonna Give You Up",
        "artists": [{ "name": "Rick Astley" }],
        "duration_ms": 213_573,
        "album": { "images": [{ "url": "https://i.scdn.co/image/large" }] },
        "popularity": 80
    })
}

#[tokio::test]
async fn play_names_the_track_and_the_device() {
    let (server, client) = spotify().await;
    Mock::given(method("PUT"))
        .and(path("/me/player/play"))
        .and(query_param("device_id", "kitchen"))
        .and(bearer_token("token"))
        .and(body_json(
            json!({ "uris": [format!("spotify:track:{SONG}")] }),
        ))
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(&server)
        .await;

    client
        .play(&song(), Some("kitchen"))
        .await
        .expect("Spotify accepted");
}

#[tokio::test]
async fn queue_names_the_track_and_the_device() {
    let (server, client) = spotify().await;
    Mock::given(method("POST"))
        .and(path("/me/player/queue"))
        .and(query_param("uri", format!("spotify:track:{SONG}")))
        .and(query_param("device_id", "kitchen"))
        .and(bearer_token("token"))
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(&server)
        .await;

    client
        .queue(&song(), Some("kitchen"))
        .await
        .expect("Spotify accepted");
}

#[tokio::test]
async fn queue_without_a_device_names_none() {
    let (server, client) = spotify().await;
    Mock::given(method("POST"))
        .and(path("/me/player/queue"))
        .and(query_param_is_missing("device_id"))
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(&server)
        .await;

    client.queue(&song(), None).await.expect("Spotify accepted");
}

#[tokio::test]
async fn next_skips_on_the_device() {
    let (server, client) = spotify().await;
    Mock::given(method("POST"))
        .and(path("/me/player/next"))
        .and(query_param("device_id", "kitchen"))
        .and(bearer_token("token"))
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(&server)
        .await;

    client
        .next(Some("kitchen"))
        .await
        .expect("Spotify accepted");
}

#[tokio::test]
async fn a_queue_with_nowhere_to_play_says_so() {
    let (server, client) = spotify().await;
    Mock::given(method("POST"))
        .and(path("/me/player/queue"))
        .respond_with(ResponseTemplate::new(404))
        .mount(&server)
        .await;

    let refused = client.queue(&song(), None).await;

    assert!(matches!(refused, Err(Error::NoDevice)), "{refused:?}");
}

#[tokio::test]
async fn search_asks_for_tracks_and_reads_them() {
    let (server, client) = spotify().await;
    Mock::given(method("GET"))
        .and(path("/search"))
        .and(query_param("q", "never gonna"))
        .and(query_param("type", "track"))
        .and(query_param("limit", "10"))
        .and(query_param("market", "from_token"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({ "tracks": { "items": [track_json()], "total": 1 } })),
        )
        .mount(&server)
        .await;

    let found = client
        .search("never gonna")
        .await
        .expect("Spotify answered");

    assert_eq!(
        found,
        vec![Track {
            id: song(),
            name: "Never Gonna Give You Up".to_owned(),
            artists: vec!["Rick Astley".to_owned()],
            duration_ms: 213_573,
            images: vec!["https://i.scdn.co/image/large".to_owned()],
            explicit: false,
        }]
    );
}

#[tokio::test]
async fn search_leaves_out_what_the_account_cannot_play() {
    let (server, client) = spotify().await;
    let mut elsewhere = track_json();
    elsewhere["id"] = json!("not-in-this-country");
    elsewhere["is_playable"] = json!(false);
    elsewhere["restrictions"] = json!({ "reason": "market" });
    let mut here = track_json();
    here["is_playable"] = json!(true);
    Mock::given(method("GET"))
        .and(path("/search"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({ "tracks": { "items": [elsewhere, here], "total": 2 } })),
        )
        .mount(&server)
        .await;

    let found = client.search("never").await.expect("Spotify answered");

    let ids: Vec<_> = found.into_iter().map(|track| track.id).collect();
    assert_eq!(ids, vec![song()]);
}

#[tokio::test]
async fn a_track_is_looked_up_by_id() {
    let (server, client) = spotify().await;
    Mock::given(method("GET"))
        .and(path(format!("/tracks/{SONG}")))
        .and(query_param("market", "from_token"))
        .respond_with(ResponseTemplate::new(200).set_body_json(track_json()))
        .mount(&server)
        .await;

    let track = client.track(&song()).await.expect("Spotify answered");

    assert_eq!(track.duration_ms, 213_573);
}

#[tokio::test]
async fn playback_is_none_when_nothing_plays() {
    let (server, client) = spotify().await;
    Mock::given(method("GET"))
        .and(path("/me/player"))
        .respond_with(ResponseTemplate::new(204))
        .mount(&server)
        .await;

    assert_eq!(client.playback().await.expect("Spotify answered"), None);
}

#[tokio::test]
async fn playback_names_a_replaced_track_by_the_id_that_was_asked_for() {
    let (server, client) = spotify().await;
    let mut item = track_json();
    item["id"] = json!("another-recording");
    item["linked_from"] = json!({ "id": SONG, "type": "track" });
    Mock::given(method("GET"))
        .and(path("/me/player"))
        .and(query_param("market", "from_token"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "is_playing": true,
            "progress_ms": 1_000,
            "item": item,
            "device": { "id": "kitchen", "name": "Kitchen", "is_active": true, "type": "Speaker" }
        })))
        .mount(&server)
        .await;

    let playback = client.playback().await.expect("Spotify answered");

    assert_eq!(playback.and_then(|playback| playback.track), Some(song()));
}

#[tokio::test]
async fn playback_says_what_plays_and_where() {
    let (server, client) = spotify().await;
    Mock::given(method("GET"))
        .and(path("/me/player"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "is_playing": true,
            "progress_ms": 42_000,
            "item": track_json(),
            "device": { "id": "kitchen", "name": "Kitchen", "is_active": true, "type": "Speaker" }
        })))
        .mount(&server)
        .await;

    let playback = client.playback().await.expect("Spotify answered");

    assert_eq!(
        playback,
        Some(Playback {
            is_playing: true,
            progress_ms: 42_000,
            track: Some(song()),
            device: Device {
                id: Some("kitchen".to_owned()),
                name: "Kitchen".to_owned(),
                is_active: true,
                kind: "Speaker".to_owned(),
            },
        })
    );
}

#[tokio::test]
async fn devices_are_listed() {
    let (server, client) = spotify().await;
    Mock::given(method("GET"))
        .and(path("/me/player/devices"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "devices": [{ "id": null, "name": "Car", "is_active": false }]
        })))
        .mount(&server)
        .await;

    let devices = client.devices().await.expect("Spotify answered");

    assert_eq!(devices[0].id, None, "a restricted device has no id");
    assert_eq!(devices[0].name, "Car");
}

#[tokio::test]
async fn each_refusal_has_its_own_error() {
    let cases = [
        (ResponseTemplate::new(401), "SignedOut"),
        (
            ResponseTemplate::new(403).set_body_string("PREMIUM_REQUIRED"),
            "Refused(\"PREMIUM_REQUIRED\")",
        ),
        (ResponseTemplate::new(404), "NoDevice"),
        (
            ResponseTemplate::new(429).insert_header("Retry-After", "7"),
            "SlowDown(7s)",
        ),
        (ResponseTemplate::new(502), "Unexpected(502)"),
    ];

    for (answer, expected) in cases {
        let (server, client) = spotify().await;
        Mock::given(method("PUT"))
            .respond_with(answer)
            .mount(&server)
            .await;

        let error = client
            .play(&song(), None)
            .await
            .expect_err("Spotify refused");

        assert_eq!(format!("{error:?}"), expected);
    }
}

#[tokio::test]
async fn a_refresh_sends_no_client_secret() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/token"))
        .and(header("content-type", "application/x-www-form-urlencoded"))
        .and(body_string(
            "grant_type=refresh_token&refresh_token=old&client_id=app",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "access_token": "new",
            "token_type": "Bearer",
            "expires_in": 3600,
            "refresh_token": "rotated"
        })))
        .mount(&server)
        .await;

    let tokens = refresh_at(&server.uri(), "app", "old")
        .await
        .expect("Spotify answered");

    assert_eq!(
        tokens,
        Tokens {
            access_token: "new".to_owned(),
            refresh_token: Some("rotated".to_owned()),
            expires_in: 3600,
        }
    );
}

#[tokio::test]
async fn a_dead_refresh_token_means_signing_in_again() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/token"))
        .respond_with(ResponseTemplate::new(400).set_body_json(json!({ "error": "invalid_grant" })))
        .mount(&server)
        .await;

    let error = refresh_at(&server.uri(), "app", "old")
        .await
        .expect_err("Spotify refused");

    assert!(matches!(error, Error::SignedOut), "{error:?}");
}

/// Spotify answers 400 for a wrong client id too. That is the app's fault,
/// and signing in again would not help.
#[tokio::test]
async fn a_refresh_spotify_rejects_for_another_reason_keeps_the_sign_in() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/token"))
        .respond_with(
            ResponseTemplate::new(400).set_body_json(json!({ "error": "invalid_client" })),
        )
        .mount(&server)
        .await;

    let error = refresh_at(&server.uri(), "app", "old")
        .await
        .expect_err("Spotify refused");

    assert!(
        matches!(error, Error::Unexpected(StatusCode::BAD_REQUEST)),
        "{error:?}"
    );
}

/// Talks to the real Spotify, so it is not part of the gates. Run it by hand
/// after touching the TLS set-up: `cargo test -- --ignored`.
#[tokio::test]
#[ignore = "needs the internet"]
async fn the_real_spotify_answers_over_tls() {
    let refused = Spotify::new("not-a-token")
        .track(&TrackId("4uLU6hMCjMI75M1A2tKUQC".to_owned()))
        .await;

    assert!(matches!(refused, Err(Error::SignedOut)), "{refused:?}");
}

#[tokio::test]
async fn pause_is_fine_when_the_music_was_already_paused() {
    let (server, client) = spotify().await;
    Mock::given(method("PUT"))
        .and(path("/me/player/pause"))
        .respond_with(ResponseTemplate::new(403).set_body_string("Restriction violated"))
        .expect(1)
        .mount(&server)
        .await;

    client.pause().await.expect("already quiet");
}

#[tokio::test]
async fn me_says_who_is_signed_in_and_whether_they_can_play() {
    let (server, client) = spotify().await;
    Mock::given(method("GET"))
        .and(path("/me"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "display_name": "Mila",
            "images": [{ "url": "https://i.scdn.co/image/mila" }],
            "product": "premium"
        })))
        .mount(&server)
        .await;

    let me = client.me().await.expect("Spotify answered");

    assert_eq!(me.name, "Mila");
    assert_eq!(me.image.as_deref(), Some("https://i.scdn.co/image/mila"));
    assert_eq!(me.premium, Some(true));
}

#[tokio::test]
async fn me_does_not_guess_about_premium_when_spotify_leaves_the_product_out() {
    let (server, client) = spotify().await;
    Mock::given(method("GET"))
        .and(path("/me"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "display_name": "Mila" })))
        .mount(&server)
        .await;

    let me = client.me().await.expect("Spotify answered");

    assert_eq!(me.premium, None);
}

#[tokio::test]
async fn me_says_a_free_account_cannot_play() {
    let (server, client) = spotify().await;
    Mock::given(method("GET"))
        .and(path("/me"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({ "display_name": "Mila", "product": "free" })),
        )
        .mount(&server)
        .await;

    let me = client.me().await.expect("Spotify answered");

    assert_eq!(me.premium, Some(false));
}

#[tokio::test]
async fn playlists_are_read_with_their_cover_and_size() {
    let (server, client) = spotify().await;
    Mock::given(method("GET"))
        .and(path("/me/playlists"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "items": [
                { "id": "p1", "name": "Friday night", "images": [{ "url": "cover" }], "tracks": { "total": 42 } },
                null,
                { "id": "p2", "name": "Empty", "images": null },
                { "id": "p3", "name": "Named the new way", "images": [], "items": { "total": 7 } }
            ]
        })))
        .mount(&server)
        .await;

    let playlists = client.playlists().await.expect("Spotify answered");

    assert_eq!(playlists.len(), 3);
    assert_eq!(playlists[2].tracks, 7);
    assert_eq!(playlists[0].name, "Friday night");
    assert_eq!(playlists[0].image.as_deref(), Some("cover"));
    assert_eq!(playlists[0].tracks, 42);
    assert_eq!(playlists[1].image, None);
}

#[tokio::test]
async fn a_playlist_gives_its_tracks_and_leaves_out_what_cannot_be_queued() {
    let (server, client) = spotify().await;
    let mut unplayable = track_json();
    unplayable["is_playable"] = json!(false);
    Mock::given(method("GET"))
        .and(path("/playlists/p1/items"))
        .and(query_param("market", "from_token"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "items": [
                { "item": track_json() },
                { "item": unplayable },
                { "item": null },
                { "item": { "id": null, "name": "A local file", "duration_ms": 1 } },
                // What Spotify called it until February 2026.
                { "track": track_json() }
            ]
        })))
        .mount(&server)
        .await;

    let tracks = client
        .playlist_tracks("p1")
        .await
        .expect("Spotify answered");

    assert_eq!(tracks.len(), 2);
    assert_eq!(tracks[0].id, song());
    assert_eq!(tracks[1].id, song());
}

#[tokio::test]
async fn top_tracks_asks_for_the_last_weeks() {
    let (server, client) = spotify().await;
    Mock::given(method("GET"))
        .and(path("/me/top/tracks"))
        .and(query_param("time_range", "short_term"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "items": [track_json()] })))
        .mount(&server)
        .await;

    let tracks = client.top_tracks().await.expect("Spotify answered");

    assert_eq!(tracks[0].name, "Never Gonna Give You Up");
    assert!(!tracks[0].explicit);
}
