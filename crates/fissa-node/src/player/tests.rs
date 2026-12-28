use std::sync::{Arc, Mutex};

use p2panda_core::Topic;
use reqwest::StatusCode;

use super::*;
use crate::node::tests::{device, eventually};
use crate::node::Node;
use fissa_core::Roster;

/// A speaker that plays nothing and remembers what it was asked to play.
#[derive(Default)]
struct Stand {
    played: Mutex<Vec<String>>,
    /// A track Spotify does not know.
    unknown: Option<&'static str>,
    signed_out: bool,
}

impl Stand {
    fn played(&self) -> Vec<String> {
        self.played.lock().expect("no test panicked").clone()
    }
}

impl Speaker for Stand {
    fn duration_ms(
        &self,
        track: &TrackId,
    ) -> impl Future<Output = Result<u32, spotify::Error>> + Send {
        std::future::ready(if self.unknown == Some(track.0.as_str()) {
            Err(spotify::Error::Unexpected(StatusCode::NOT_FOUND))
        } else {
            Ok(200)
        })
    }

    fn play(&self, track: &TrackId) -> impl Future<Output = Result<(), spotify::Error>> + Send {
        std::future::ready(if self.signed_out {
            Err(spotify::Error::SignedOut)
        } else {
            self.played
                .lock()
                .expect("no test panicked")
                .push(track.0.clone());
            Ok(())
        })
    }
}

/// A party of one on this machine, with these tracks queued in order.
async fn party_of_one(topic: u8, tracks: &[&str]) -> (Node, Arc<Fissa>) {
    let (node, _) = device().await;
    let fissa = node
        .join(Topic::from([topic; 32]), Roster::new(node.id()))
        .await
        .expect("the host joins");
    for id in tracks {
        fissa
            .act(Action::AddTrack {
                track: TrackId((*id).to_owned()),
                round: 0,
            })
            .await
            .expect("a track is added");
    }
    (node, Arc::new(fissa))
}

fn playing(fissa: &Arc<Fissa>, speaker: &Arc<Stand>) -> tokio::task::JoinHandle<Stopped> {
    let (fissa, speaker) = (Arc::clone(fissa), Arc::clone(speaker));
    tokio::spawn(async move {
        match run(&fissa, &*speaker, true).await {
            Err(stopped) => stopped,
        }
    })
}

#[tokio::test(flavor = "multi_thread")]
async fn a_party_of_one_plays_its_queue_in_order() {
    let (node, fissa) = party_of_one(10, &["first", "second"]).await;
    let speaker = Arc::new(Stand::default());

    let player = playing(&fissa, &speaker);
    let party = eventually(&fissa, "both tracks have played", |party| {
        party.plays.len() == 2
    })
    .await;
    player.abort();

    assert_eq!(speaker.played(), ["first", "second"]);
    assert_eq!(party.player.map(|player| player.member), Some(node.id()));
    assert_eq!(party.queue, vec![], "nothing is left waiting");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_track_spotify_does_not_know_is_passed_over() {
    let (_node, fissa) = party_of_one(11, &["gone", "good"]).await;
    let speaker = Arc::new(Stand {
        unknown: Some("gone"),
        ..Stand::default()
    });

    let player = playing(&fissa, &speaker);
    let party = eventually(&fissa, "the party moved past the unknown track", |party| {
        party.plays.len() == 2
    })
    .await;
    player.abort();

    assert_eq!(speaker.played(), ["good"]);
    assert_eq!(party.plays[0].duration_ms, 0, "recorded with no length");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_loop_stops_when_the_sign_in_has_expired() {
    let (_node, fissa) = party_of_one(12, &["song"]).await;
    let speaker = Arc::new(Stand {
        signed_out: true,
        ..Stand::default()
    });

    let stopped = playing(&fissa, &speaker).await.expect("the loop returned");

    assert!(matches!(stopped, Stopped::SignedOut), "{stopped:?}");
    assert_eq!(
        fissa.party().plays,
        vec![],
        "nothing was recorded as played"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_track_added_later_wakes_the_waiting_player() {
    let (_node, fissa) = party_of_one(13, &["first"]).await;
    let speaker = Arc::new(Stand::default());
    let player = playing(&fissa, &speaker);
    eventually(&fissa, "the first track has played", |party| {
        party.plays.len() == 1
    })
    .await;

    fissa
        .act(Action::AddTrack {
            track: TrackId("late".to_owned()),
            round: 0,
        })
        .await
        .expect("a track is added");
    eventually(&fissa, "the late track has played", |party| {
        party.plays.len() == 2
    })
    .await;
    player.abort();

    assert_eq!(speaker.played(), ["first", "late"]);
}
