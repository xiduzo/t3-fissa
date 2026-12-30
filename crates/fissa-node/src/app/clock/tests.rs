use std::time::{Duration, Instant};

use fissa_core::Ending;

use super::*;
use crate::app::market::tests::plays;
use crate::app::tests::{app, eventually, song};
use crate::app::Seen;

#[test]
fn a_party_that_winds_down_is_over_with_nobody_doing_anything() {
    let (app, _) = app();
    app.host(None).expect("the party starts");
    let until = node::now() + 1_500_000;
    app.end(Some(Ending::WindDown { until }))
        .expect("the host winds the party down");
    app.add(song("late")).expect_err("no new tracks");

    let asked = Instant::now();
    eventually(&app, "the party is over", |view| view.over);

    assert!(asked.elapsed() < Duration::from_secs(10));
}

#[test]
fn a_track_that_runs_out_is_gone_from_the_glance() {
    let (app, _) = app();
    app.host(None).expect("the party starts");
    app.add(song("a")).expect("a track is added");
    plays(&app, 1_500);
    let mut seen = Seen::default();
    let mut played = false;

    loop {
        let glance = app
            .next_glance(&mut seen, Duration::from_secs(10))
            .expect("the end of a track is news");
        let playing = glance.party.and_then(|party| party.playing).is_some();
        if played && !playing {
            break;
        }
        played |= playing;
    }
}
