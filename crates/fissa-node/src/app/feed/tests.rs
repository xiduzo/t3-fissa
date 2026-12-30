use std::sync::Arc;

use fissa_core::Vote;

use super::*;
use crate::app::market::tests::plays;
use crate::app::tests::{app, song};

const LONG: Duration = Duration::from_secs(30);
const SHORT: Duration = Duration::from_millis(300);

/// Takes in everything that happened until now, until it is quiet.
fn quiet(app: &App, seen: &mut Seen<()>) {
    while app.next_view(seen, SHORT).is_some() {}
}

#[test]
fn a_reader_gets_the_view_as_it_is_and_then_sleeps_until_a_change() {
    let (app, _) = app();
    app.host(None).expect("the party starts");
    let mut seen = Seen::default();

    let first = app.next_view(&mut seen, LONG).expect("the view as it is");
    assert!(first.invite.is_some());
    quiet(&app, &mut seen);
    let asked = Instant::now();
    assert_eq!(app.next_view(&mut seen, SHORT), None, "nothing happened");
    assert!(
        asked.elapsed() >= SHORT,
        "it waited, and did not ask around"
    );

    let app = Arc::new(app);
    let later = std::thread::spawn({
        let app = Arc::clone(&app);
        move || {
            std::thread::sleep(SHORT);
            app.add(song("a")).expect("a track is added");
        }
    });
    let next = app.next_view(&mut seen, LONG).expect("the add wakes it");

    assert_eq!(next.queue.len(), 1);
    assert!(next.version > first.version);
    later.join().expect("the add went well");
}

#[test]
fn many_changes_at_once_are_one_answer() {
    let (app, _) = app();
    app.host(None).expect("the party starts");
    let mut seen = Seen::default();
    quiet(&app, &mut seen);

    for id in ["a", "b", "c", "d", "e"] {
        app.add(song(id)).expect("a track is added");
    }

    let next = app.next_view(&mut seen, LONG).expect("there is news");
    assert_eq!(
        next.queue.len(),
        5,
        "the newest state, and no step on the way"
    );
    assert_eq!(app.next_view(&mut seen, SHORT), None);
}

#[test]
fn every_reader_has_a_place_of_its_own() {
    let (app, _) = app();
    let (mut one, mut other) = (Seen::default(), Seen::default());

    assert!(app.next_view(&mut one, LONG).is_some());
    assert!(app.next_view(&mut other, LONG).is_some());
}

#[test]
fn a_glance_says_what_plays_and_sleeps_through_a_vote() {
    let (app, _) = app();
    let mut seen = Seen::default();
    let outside = app
        .next_glance(&mut seen, LONG)
        .expect("the glance as it is");
    assert_eq!(outside.party, None);

    app.host(Some("Kitchen")).expect("the party starts");
    app.add(song("a")).expect("a track is added");
    app.add(song("b")).expect("a track is added");
    plays(&app, 60_000);
    let party = loop {
        let glance = app.next_glance(&mut seen, LONG).expect("a glance");
        if let Some(party) = glance.party.filter(|party| party.playing.is_some()) {
            break party;
        }
    };
    assert_eq!((party.name.as_str(), party.waiting), ("Kitchen", 1));
    let playing = party.playing.expect("a track plays");
    assert_eq!(playing.ends_at_ms - playing.started_at_ms, 60_000);
    assert_eq!(party.next.map(|next| next.id).as_deref(), Some("b"));

    while app.next_glance(&mut seen, SHORT).is_some() {}
    app.vote("b", Vote::Up).expect("a vote is cast");
    assert_eq!(app.next_glance(&mut seen, SHORT), None, "it shows no votes");
    app.leave(true);
    let left = app.next_glance(&mut seen, LONG).expect("the party is gone");
    assert_eq!(left.party, None);
}
