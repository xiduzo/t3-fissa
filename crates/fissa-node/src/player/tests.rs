use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;

use fissa_core::{HostAction, Vote};
use p2panda_core::Topic;
use reqwest::StatusCode;

use super::*;
use crate::node::tests::{add, device, eventually};
use crate::node::Node;

/// A speaker that makes no sound and remembers what it was asked. It keeps
/// time as Spotify does: a track runs for its length, then the first track
/// of its own queue starts, and with none it falls silent.
#[derive(Default)]
struct Stand {
    asked: Mutex<Vec<String>>,
    deck: Mutex<Deck>,
    /// A track Spotify does not know.
    unknown: Option<&'static str>,
    signed_out: bool,
    /// How long every track is. 0 is a fifth of a second: too short to be
    /// lined up, so the loop starts each track itself.
    length_ms: u32,
    /// The speaker takes nothing into its queue.
    refuses_the_queue: bool,
}

#[derive(Default)]
struct Deck {
    /// The track that is on, and when it started.
    on: Option<(String, Instant)>,
    queue: VecDeque<String>,
}

impl Stand {
    fn of_tracks_lasting(length: Duration) -> Self {
        Self {
            length_ms: u32::try_from(length.as_millis()).expect("a short track"),
            ..Self::default()
        }
    }

    /// What the loop asked of the speaker, in order: a track's id for a
    /// start, `+id` for a hand-over to its queue, `>` for a skip to the next
    /// in its queue and `(pause)`.
    fn asked(&self) -> Vec<String> {
        self.asked.lock().expect("no test panicked").clone()
    }

    fn note(&self, what: String) {
        self.asked.lock().expect("no test panicked").push(what);
    }

    fn length(&self) -> Duration {
        Duration::from_millis(u64::from(match self.length_ms {
            0 => 200,
            length => length,
        }))
    }

    /// The deck as it is now: tracks that ran out made room for the next
    /// in the queue.
    fn deck(&self) -> MutexGuard<'_, Deck> {
        let mut deck = self.deck.lock().expect("no test panicked");
        while let Some((_, started)) = &deck.on {
            let over = *started + self.length();
            if Instant::now() < over {
                break;
            }
            deck.on = deck.queue.pop_front().map(|next| (next, over));
        }
        deck
    }
}

impl Speaker for Stand {
    fn duration_ms(
        &self,
        track: &TrackId,
    ) -> impl Future<Output = Result<u32, spotify::Error>> + Send {
        let length = u32::try_from(self.length().as_millis()).expect("a short track");
        std::future::ready(if self.unknown == Some(track.0.as_str()) {
            Err(spotify::Error::Unexpected(StatusCode::NOT_FOUND))
        } else {
            Ok(length)
        })
    }

    fn play(&self, track: &TrackId) -> impl Future<Output = Result<(), spotify::Error>> + Send {
        std::future::ready(if self.signed_out {
            Err(spotify::Error::SignedOut)
        } else {
            self.deck().on = Some((track.0.clone(), Instant::now()));
            self.note(track.0.clone());
            Ok(())
        })
    }

    fn pause(&self) -> impl Future<Output = Result<(), spotify::Error>> + Send {
        self.deck().on = None;
        self.note("(pause)".to_owned());
        std::future::ready(Ok(()))
    }

    fn heard(&self) -> impl Future<Output = Result<Option<Heard>, spotify::Error>> + Send {
        let heard = self.deck().on.as_ref().map(|(track, started)| Heard {
            track: Some(TrackId(track.clone())),
            progress_ms: u32::try_from(started.elapsed().as_millis()).expect("a short track"),
            playing: true,
        });
        std::future::ready(Ok(heard))
    }

    fn queue(&self, track: &TrackId) -> impl Future<Output = Result<(), spotify::Error>> + Send {
        self.note(format!("+{}", track.0));
        std::future::ready(if self.refuses_the_queue {
            Err(spotify::Error::NoDevice)
        } else {
            self.deck().queue.push_back(track.0.clone());
            Ok(())
        })
    }

    fn next(&self) -> impl Future<Output = Result<(), spotify::Error>> + Send {
        let mut deck = self.deck();
        deck.on = deck.queue.pop_front().map(|next| (next, Instant::now()));
        drop(deck);
        self.note(">".to_owned());
        std::future::ready(Ok(()))
    }
}

/// A party of one on this machine, with these tracks queued in order.
async fn party_of_one(topic: u8, tracks: &[&str]) -> (Node, Arc<Fissa>) {
    let (node, _) = device().await;
    let fissa = node
        .join(Topic::from([topic; 32]), node.id())
        .await
        .expect("the host joins");
    for id in tracks {
        fissa.act(add(id)).await.expect("a track is added");
    }
    (node, Arc::new(fissa))
}

/// Runs the loop on a device whose app is on the screen.
fn playing(fissa: &Arc<Fissa>, speaker: &Arc<Stand>) -> tokio::task::JoinHandle<Stopped> {
    playing_when(fissa, speaker, watch::channel(false).1)
}

fn playing_when(
    fissa: &Arc<Fissa>,
    speaker: &Arc<Stand>,
    away: watch::Receiver<bool>,
) -> tokio::task::JoinHandle<Stopped> {
    let (fissa, speaker) = (Arc::clone(fissa), Arc::clone(speaker));
    tokio::spawn(async move {
        match run(&fissa, &*speaker, true, away).await {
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

    assert_eq!(speaker.asked(), ["first", "second"]);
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

    assert_eq!(speaker.asked(), ["good"]);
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

    fissa.act(add("late")).await.expect("a track is added");
    eventually(&fissa, "the late track has played", |party| {
        party.plays.len() == 2
    })
    .await;
    player.abort();

    assert_eq!(speaker.asked(), ["first", "late"]);
}

/// Long enough to be lined up, short enough for a test to sit through.
const FOUR_SECONDS: Duration = Duration::from_secs(4);

fn track(id: &str) -> TrackId {
    TrackId(id.to_owned())
}

#[tokio::test(flavor = "multi_thread")]
async fn the_next_track_is_handed_to_the_speaker_and_not_started_again() {
    let (_node, fissa) = party_of_one(14, &["first", "second"]).await;
    let speaker = Arc::new(Stand::of_tracks_lasting(FOUR_SECONDS));

    let player = playing(&fissa, &speaker);
    let party = eventually(&fissa, "the second track is lined up", |party| {
        !party.lined_up.is_empty()
    })
    .await;
    assert_eq!(party.plays.len(), 1, "while the first one plays");
    assert!(party.queue[0].lined_up);
    let party = eventually(&fissa, "both tracks have played", |party| {
        party.plays.len() == 2
    })
    .await;
    player.abort();

    assert_eq!(
        speaker.asked(),
        ["first", "+second"],
        "the speaker moved on by itself"
    );
    assert_eq!(party.plays[1].track, track("second"));
    assert_eq!(party.plays[1].duration_ms, 4_000);
    let gap = party.plays[1].started_at.abs_diff(party.plays[0].ends_at());
    assert!(
        gap < 1_000_000,
        "recorded as started when the speaker started it: {gap}"
    );
    assert_eq!(party.lined_up, []);
}

#[tokio::test(flavor = "multi_thread")]
async fn votes_after_the_line_up_do_not_change_what_plays_next() {
    let (_node, fissa) = party_of_one(15, &["first", "second", "third"]).await;
    let speaker = Arc::new(Stand::of_tracks_lasting(FOUR_SECONDS));
    let player = playing(&fissa, &speaker);
    eventually(&fissa, "the second track is lined up", |party| {
        !party.lined_up.is_empty()
    })
    .await;

    let vote = Action::Vote {
        track: track("third"),
        round: 0,
        vote: Vote::Up,
    };
    fissa.act(vote).await.expect("a vote is cast");
    let party = fissa.party();
    assert_eq!(party.queue[0].track, track("second"));
    assert_eq!((party.queue[0].score, party.queue[1].score), (0, 1));

    let party = eventually(&fissa, "the next track has started", |party| {
        party.plays.len() == 2
    })
    .await;
    player.abort();

    assert_eq!(party.plays[1].track, track("second"));
    assert_eq!(speaker.asked(), ["first", "+second"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_track_the_speaker_refuses_is_started_as_before() {
    let (_node, fissa) = party_of_one(16, &["first", "second"]).await;
    let speaker = Arc::new(Stand {
        refuses_the_queue: true,
        ..Stand::of_tracks_lasting(FOUR_SECONDS)
    });

    let player = playing(&fissa, &speaker);
    let party = eventually(&fissa, "both tracks have played", |party| {
        party.plays.len() == 2
    })
    .await;
    player.abort();

    assert_eq!(speaker.asked(), ["first", "+second", "second"]);
    let gap = party.plays[1].started_at.abs_diff(party.plays[0].ends_at());
    assert!(gap < 1_000_000, "when the first one ended: {gap}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_loop_that_starts_again_does_not_hand_the_track_over_twice() {
    let (_node, fissa) = party_of_one(17, &["first", "second"]).await;
    let speaker = Arc::new(Stand::of_tracks_lasting(FOUR_SECONDS));
    let before = playing(&fissa, &speaker);
    eventually(&fissa, "the second track is lined up", |party| {
        !party.lined_up.is_empty()
    })
    .await;
    before.abort();
    let _ = before.await;

    let after = playing(&fissa, &speaker);
    let party = eventually(&fissa, "both tracks have played", |party| {
        party.plays.len() == 2
    })
    .await;
    after.abort();

    assert_eq!(speaker.asked(), ["first", "+second"]);
    assert_eq!(party.plays[1].track, track("second"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_skip_moves_the_speaker_on_to_the_track_that_is_lined_up() {
    let (_node, fissa) = party_of_one(18, &["first", "second"]).await;
    let speaker = Arc::new(Stand::of_tracks_lasting(Duration::from_secs(30)));
    let player = playing(&fissa, &speaker);
    // Thirty seconds: lined up after ten, and skipped long before the end.
    let party = eventually(&fissa, "the second track is lined up", |party| {
        !party.lined_up.is_empty()
    })
    .await;

    let skip = Action::Host {
        term: 0,
        does: HostAction::Skip {
            play: party.plays[0].id,
        },
    };
    fissa.act(skip).await.expect("the host skips");
    let party = eventually(&fissa, "the second track has started", |party| {
        party.plays.len() == 2
    })
    .await;
    player.abort();

    assert_eq!(
        speaker.asked(),
        ["first", "+second", ">"],
        "a start would leave the track in the speaker's queue, to play twice"
    );
    assert_eq!(party.plays[1].track, track("second"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_lined_up_track_that_is_taken_back_is_replaced_when_the_speaker_gets_to_it() {
    let (_node, fissa) = party_of_one(19, &["first", "second", "third"]).await;
    let speaker = Arc::new(Stand::of_tracks_lasting(FOUR_SECONDS));
    let player = playing(&fissa, &speaker);
    let party = eventually(&fissa, "the second track is lined up", |party| {
        !party.lined_up.is_empty()
    })
    .await;

    let take_back = Action::RemoveTrack {
        add: party.queue[0].add,
    };
    fissa.act(take_back).await.expect("the track is taken back");
    let party = eventually(&fissa, "the next track has started", |party| {
        party.plays.len() == 2
    })
    .await;
    player.abort();

    assert_eq!(party.plays[1].track, track("third"));
    assert_eq!(speaker.asked(), ["first", "+second", "third"]);
    assert!(
        speaker.deck().queue.is_empty(),
        "the track that was taken back is out of the speaker's queue"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_device_that_goes_away_hands_three_tracks_over_at_once() {
    let (_node, fissa) = party_of_one(20, &["first", "a", "b", "c", "d"]).await;
    let speaker = Arc::new(Stand::of_tracks_lasting(Duration::from_secs(60)));
    let (away, told) = watch::channel(false);
    let player = playing_when(&fissa, &speaker, told);
    eventually(&fissa, "the first track plays", |party| {
        party.plays.len() == 1
    })
    .await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(speaker.asked(), ["first"], "the end is a minute off");

    let left = Instant::now();
    away.send_replace(true);
    let party = eventually(&fissa, "three tracks are lined up", |party| {
        party.lined_up.len() == 3
    })
    .await;
    assert!(left.elapsed() < Duration::from_secs(2), "at once");
    tokio::time::sleep(Duration::from_millis(300)).await;
    player.abort();

    assert_eq!(speaker.asked(), ["first", "+a", "+b", "+c"]);
    let fixed: Vec<bool> = party.queue.iter().map(|queued| queued.lined_up).collect();
    assert_eq!(fixed, [true, true, true, false]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_device_that_slept_through_tracks_writes_down_what_played() {
    let (_node, fissa) = party_of_one(21, &["first", "a", "b", "c"]).await;
    let speaker = Arc::new(Stand::of_tracks_lasting(FOUR_SECONDS));
    let before = playing_when(&fissa, &speaker, watch::channel(true).1);
    eventually(&fissa, "three tracks are lined up", |party| {
        party.lined_up.len() == 3
    })
    .await;
    // The system stops the app, and it wakes in the middle of the third.
    before.abort();
    let _ = before.await;
    tokio::time::sleep(Duration::from_secs(9)).await;
    assert_eq!(fissa.party().plays.len(), 1, "nobody wrote anything down");

    let after = playing(&fissa, &speaker);
    let party = eventually(&fissa, "the tracks that played are there", |party| {
        party.plays.len() == 3
    })
    .await;
    after.abort();

    let played: Vec<&str> = party
        .plays
        .iter()
        .map(|play| play.track.0.as_str())
        .collect();
    assert_eq!(played, ["first", "a", "b"]);
    for pair in party.plays.windows(2) {
        let gap = pair[1].started_at.abs_diff(pair[0].ends_at());
        assert!(gap < 1_000_000, "each began when the last one ended: {gap}");
    }
    assert_eq!(party.lined_up.len(), 1, "the speaker still holds c");
    assert_eq!(speaker.asked(), ["first", "+a", "+b", "+c"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_track_taken_back_with_more_behind_it_is_skipped_on_the_speaker() {
    let (_node, fissa) = party_of_one(22, &["first", "a", "b"]).await;
    let speaker = Arc::new(Stand::of_tracks_lasting(FOUR_SECONDS));
    let player = playing_when(&fissa, &speaker, watch::channel(true).1);
    let party = eventually(&fissa, "both tracks are lined up", |party| {
        party.lined_up.len() == 2
    })
    .await;

    let take_back = Action::RemoveTrack {
        add: party.queue[0].add,
    };
    fissa.act(take_back).await.expect("the track is taken back");
    let party = eventually(&fissa, "the next track has started", |party| {
        party.plays.len() == 2
    })
    .await;
    player.abort();

    assert_eq!(party.plays[1].track, track("b"));
    assert_eq!(
        speaker.asked(),
        ["first", "+a", "+b", ">"],
        "a start would leave b in the speaker's queue, to play twice"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn nothing_is_handed_over_behind_a_track_the_speaker_refused() {
    let (_node, fissa) = party_of_one(23, &["first", "a", "b"]).await;
    let speaker = Arc::new(Stand {
        refuses_the_queue: true,
        ..Stand::of_tracks_lasting(FOUR_SECONDS)
    });

    let player = playing_when(&fissa, &speaker, watch::channel(true).1);
    let party = eventually(&fissa, "the next track has started", |party| {
        party.plays.len() == 2
    })
    .await;
    player.abort();

    assert_eq!(party.plays[1].track, track("a"));
    let asked = speaker.asked();
    assert_eq!(asked[..3], ["first", "+a", "a"], "{asked:?}");
}
