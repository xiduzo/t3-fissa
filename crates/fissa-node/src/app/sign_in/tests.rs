use std::time::Instant;

use serde_json::json;
use tokio::runtime::Runtime;
use wiremock::matchers::{body_string_contains, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use super::*;
use crate::app::tests::app;
use crate::app::Seen;

fn accounts() -> (Runtime, MockServer) {
    let runtime = Runtime::new().expect("a runtime");
    let server = runtime.block_on(MockServer::start());
    (runtime, server)
}

fn keys(refresh_token: &str, expires_in: Duration) -> Keys {
    Keys {
        client_id: "app".to_owned(),
        access_token: "old".to_owned(),
        refresh_token: refresh_token.to_owned(),
        expires_at_ms: node::now() / 1_000 + u64::try_from(expires_in.as_millis()).expect("short"),
    }
}

const HOUR: Duration = Duration::from_secs(3_600);

fn answers(accounts: &(Runtime, MockServer), to: &str, times: u64, answer: ResponseTemplate) {
    let mock = Mock::given(method("POST"))
        .and(path("/api/token"))
        .and(body_string_contains(format!("refresh_token={to}")))
        .respond_with(answer)
        .expect(times);
    accounts.0.block_on(mock.mount(&accounts.1));
}

fn fresh() -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(json!({
        "access_token": "new",
        "token_type": "Bearer",
        "expires_in": 3600,
        "refresh_token": "second"
    }))
}

#[test]
fn a_token_about_to_expire_is_renewed_without_the_app() {
    let accounts = accounts();
    answers(&accounts, "first", 1, fresh());
    let (app, _) = app();
    let mut seen = Seen::default();
    let before = app.glance().sign_in;

    app.stay_signed_in_at(
        &accounts.1.uri(),
        keys("first", Duration::from_secs(60)),
        None,
        None,
    );

    let gives_up = Instant::now() + Duration::from_secs(30);
    while app.glance().sign_in == before {
        assert!(Instant::now() < gives_up, "no new token came");
        let _ = app.next_glance(&mut seen, Duration::from_secs(1));
    }
    let kept = app.keys().expect("still signed in");
    assert_eq!(
        (kept.access_token.as_str(), kept.refresh_token.as_str()),
        ("new", "second"),
        "the app has these to store"
    );
    assert!(kept.expires_at_ms > node::now() / 1_000 + 3_500_000);
}

#[test]
fn two_who_ask_at_once_trade_the_refresh_token_once() {
    let accounts = accounts();
    answers(
        &accounts,
        "first",
        1,
        fresh().set_delay(Duration::from_millis(300)),
    );
    let (app, _) = app();
    app.stay_signed_in_at(&accounts.1.uri(), keys("first", HOUR), None, None);

    let (one, other) = std::thread::scope(|scope| {
        let one = scope.spawn(|| app.renew());
        let other = scope.spawn(|| app.renew());
        (one.join(), other.join())
    });

    assert_eq!(one.expect("it answers"), Renewed::Fresh);
    assert_eq!(other.expect("it answers"), Renewed::Fresh);
}

#[test]
fn a_dead_refresh_token_ends_the_sign_in_and_says_so() {
    let accounts = accounts();
    let dead = ResponseTemplate::new(400).set_body_json(json!({ "error": "invalid_grant" }));
    answers(&accounts, "first", 1, dead);
    let (app, _) = app();
    let before = app.glance().sign_in;
    app.stay_signed_in_at(&accounts.1.uri(), keys("first", HOUR), None, None);

    assert_eq!(app.renew(), Renewed::SignedOut);

    assert_eq!(app.keys(), None);
    assert!(app.glance().sign_in > before);
    assert_eq!(
        app.renew(),
        Renewed::SignedOut,
        "Spotify is not asked again"
    );
}

#[test]
fn a_spotify_that_cannot_be_reached_keeps_the_sign_in() {
    let accounts = accounts();
    answers(&accounts, "first", 1, ResponseTemplate::new(503));
    let (app, _) = app();
    let kept = keys("first", HOUR);
    app.stay_signed_in_at(&accounts.1.uri(), kept.clone(), None, None);

    assert_eq!(app.renew(), Renewed::Later);

    assert_eq!(app.keys(), Some(kept));
}
