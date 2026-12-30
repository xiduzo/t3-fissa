//! The player loop: this device plays the party's music.
//!
//! `fissa_core::step` decides, this loop acts. It asks what to do, does it
//! on Spotify, records it in the party, and asks again. Every device that
//! may play runs the loop: most of the time it waits, and it takes over when
//! the player goes quiet.
//!
//! Near the end of a track the loop hands the next one to the speaker's own
//! queue, so the speaker moves on by itself if this device misses the
//! moment. The line-up is written to the party before the speaker is asked:
//! a loop that restarts in between finds it there and does not hand the
//! track over a second time.
//!
//! When the system may stop this app soon, the loop is told so (`away`). It
//! then hands over several tracks at once, one line-up for each. The loop
//! does not notice that it slept: it looks at its speaker as always, and
//! writes down one by one the tracks that went by.

use std::convert::Infallible;
use std::future::Future;
use std::time::Duration;

use fissa_core::{
    follow, may_line_up, step, Action, Follow, Followed, Heard, Step, TrackId, Tried, Tries,
    LOOK_EVERY,
};
use thiserror::Error;
use tokio::sync::watch;

use crate::node::{self, now, Fissa};
use crate::spotify::{self, Spotify};

/// Where the music comes out. Spotify in the app, a stand-in in tests.
pub trait Speaker {
    /// How long a track is, in milliseconds.
    fn duration_ms(
        &self,
        track: &TrackId,
    ) -> impl Future<Output = Result<u32, spotify::Error>> + Send;

    /// Starts a track now.
    fn play(&self, track: &TrackId) -> impl Future<Output = Result<(), spotify::Error>> + Send;

    /// Stops the music.
    fn pause(&self) -> impl Future<Output = Result<(), spotify::Error>> + Send;

    /// What the speaker is doing. `None` when it has nothing on.
    fn heard(&self) -> impl Future<Output = Result<Option<Heard>, spotify::Error>> + Send;

    /// Adds a track to the speaker's own queue: it plays after the current
    /// one, and cannot be taken out again.
    fn queue(&self, track: &TrackId) -> impl Future<Output = Result<(), spotify::Error>> + Send;

    /// Skips to the next track in the speaker's own queue.
    fn next(&self) -> impl Future<Output = Result<(), spotify::Error>> + Send;
}

/// Spotify, playing on one chosen device or on whichever is active.
pub struct OnSpotify {
    pub spotify: Spotify,
    pub device: Option<String>,
}

impl Speaker for OnSpotify {
    async fn duration_ms(&self, track: &TrackId) -> Result<u32, spotify::Error> {
        Ok(self.spotify.track(track).await?.duration_ms)
    }

    async fn play(&self, track: &TrackId) -> Result<(), spotify::Error> {
        self.spotify.play(track, self.device.as_deref()).await
    }

    async fn pause(&self) -> Result<(), spotify::Error> {
        self.spotify.pause().await
    }

    async fn heard(&self) -> Result<Option<Heard>, spotify::Error> {
        let playback = self.spotify.playback().await?;
        Ok(playback.map(|playback| Heard {
            track: playback.track,
            progress_ms: playback.progress_ms,
            playing: playback.is_playing,
        }))
    }

    async fn queue(&self, track: &TrackId) -> Result<(), spotify::Error> {
        self.spotify.queue(track, self.device.as_deref()).await
    }

    async fn next(&self) -> Result<(), spotify::Error> {
        self.spotify.next(self.device.as_deref()).await
    }
}

/// What this run of the loop knows about its speaker that the party does
/// not say. A loop that starts again knows none of it, and believes the
/// party.
#[derive(Default)]
struct Memory {
    /// What happened to each line-up the speaker holds.
    tries: Tries,
    /// A track Spotify does not know: it cannot be lined up.
    unknown: Option<TrackId>,
}

/// What ends a wait of the loop before its time.
struct Wakes {
    /// The party changed.
    party: watch::Receiver<u64>,
    /// The system may stop this app soon, or no longer.
    away: watch::Receiver<bool>,
}

/// How long the loop waits before it asks again whether a track can be
/// lined up, when the speaker was not ready for it.
const ASK_AGAIN: Duration = Duration::from_secs(2);

/// Why the loop stopped. Each of these needs the app or its user.
#[derive(Debug, Error)]
pub enum Stopped {
    /// Sign in again, or refresh the token, and run the loop again.
    #[error("the Spotify sign-in has expired")]
    SignedOut,
    /// Open Spotify on a device, or pick one, and run the loop again.
    #[error("no Spotify device is active")]
    NoDevice,
    /// Spotify will not let this account play. Usually: no Premium.
    #[error("Spotify refused to play: {0}")]
    Refused(String),
    #[error("could not reach Spotify: {0}")]
    Offline(reqwest::Error),
    #[error("Spotify answered {0}")]
    Spotify(reqwest::StatusCode),
    #[error(transparent)]
    Party(#[from] node::Error),
}

/// Runs the player loop for one party. It only returns when it has to stop.
///
/// `can_play` says whether this device may become the player: it is signed in
/// to a Spotify Premium account and its owner allows it. With `false` the
/// loop only waits, so there is no need to run it.
///
/// `away` is `true` while the system may stop this app soon. A change of it
/// is acted on at once.
///
/// # Errors
///
/// See [`Stopped`].
pub async fn run(
    fissa: &Fissa,
    speaker: &impl Speaker,
    can_play: bool,
    away: watch::Receiver<bool>,
) -> Result<Infallible, Stopped> {
    let me = fissa.me();
    let mut wakes = Wakes {
        party: fissa.changes(),
        away,
    };
    let mut memory = Memory::default();
    loop {
        // Mark both as seen before reading the party, so a change that lands
        // while this turn is busy wakes the next wait.
        wakes.party.borrow_and_update();
        let away = *wakes.away.borrow_and_update();
        let party = fissa.party();
        memory
            .tries
            .retain(|line_up, _| party.lined_up.iter().any(|next| next.id == *line_up));
        let action = match step(&party, &me, can_play, away, now()) {
            Step::Claim { term } => Action::ClaimPlayer { term },
            Step::Settle {
                spend,
                term,
                accepted,
            } => Action::SpendSettled {
                spend,
                term,
                accepted,
            },
            Step::Start { track, term } => {
                let duration_ms = start(speaker, &track).await?;
                Action::TrackStarted {
                    track,
                    term,
                    duration_ms,
                    progress_ms: 0,
                }
            }
            Step::LineUp {
                track,
                term,
                playing,
            } => {
                let lined_up = line_up(fissa, speaker, &mut memory, track, term, &playing).await?;
                if !lined_up {
                    wait(Some(now() + micros(ASK_AGAIN)), &mut wakes).await;
                }
                continue;
            }
            Step::Follow(from) => match followed(speaker, &mut memory, from, &mut wakes).await? {
                Some(started) => started,
                None => continue,
            },
            Step::Drop { track, term } => Action::TrackDropped { track, term },
            Step::OpenDuel {
                term,
                a,
                b,
                closes_at,
                call,
            } => Action::DuelOpened {
                term,
                a,
                b,
                closes_at,
                call,
            },
            Step::CloseDuel {
                term,
                duel,
                winner,
                a_votes,
                b_votes,
            } => Action::DuelClosed {
                term,
                duel,
                winner,
                a_votes,
                b_votes,
            },
            Step::Stop { until } => {
                // Best effort: if Spotify cannot be reached, the track runs
                // out by itself.
                let _ = speaker.pause().await;
                wait(Some(until), &mut wakes).await;
                continue;
            }
            Step::Wait { until } => {
                wait(until, &mut wakes).await;
                continue;
            }
        };
        fissa.act(action).await?;
    }
}

fn micros(time: Duration) -> u64 {
    u64::try_from(time.as_micros()).unwrap_or(u64::MAX)
}

/// Fixes the next track to follow and hands it to the speaker's own queue.
/// Says whether it did: `false` when the speaker is not ready for it, when it
/// refused the one before, or when Spotify does not know the track.
///
/// The line-up is written before the speaker is asked. If the speaker then
/// refuses, the loop remembers, and starts the track itself when its time
/// comes.
async fn line_up(
    fissa: &Fissa,
    speaker: &impl Speaker,
    memory: &mut Memory,
    track: TrackId,
    term: u64,
    playing: &TrackId,
) -> Result<bool, Stopped> {
    // Behind a track the speaker refused, this one would play too early.
    let refused = memory.tries.values().any(|tried| tried.failed);
    if refused || memory.unknown.as_ref() == Some(&track) {
        return Ok(false);
    }
    let heard = match speaker.heard().await {
        Ok(heard) => heard,
        Err(spotify::Error::SignedOut) => return Err(Stopped::SignedOut),
        // Not now: the track is started as before if this goes on.
        Err(_) => return Ok(false),
    };
    if !may_line_up(heard.as_ref(), playing) {
        return Ok(false);
    }
    let duration_ms = match speaker.duration_ms(&track).await {
        Ok(duration_ms) => duration_ms,
        Err(spotify::Error::SignedOut) => return Err(Stopped::SignedOut),
        Err(spotify::Error::Unexpected(
            reqwest::StatusCode::NOT_FOUND | reqwest::StatusCode::BAD_REQUEST,
        )) => {
            memory.unknown = Some(track);
            return Ok(false);
        }
        Err(_) => return Ok(false),
    };
    let action = Action::TrackLinedUp {
        track: track.clone(),
        term,
        duration_ms,
    };
    let lined_up = fissa.act(action).await?;
    let failed = speaker.queue(&track).await.is_err();
    let tried = Tried {
        failed,
        skipped_at: None,
    };
    memory.tries.insert(lined_up.id, tried);
    Ok(true)
}

/// Looks at the speaker and does what [`follow`] says about the tracks that
/// were lined up. Gives the play to record, or `None` when there is none yet.
async fn followed(
    speaker: &impl Speaker,
    memory: &mut Memory,
    from: Follow,
    wakes: &mut Wakes,
) -> Result<Option<Action>, Stopped> {
    let heard = match speaker.heard().await {
        Ok(heard) => heard,
        Err(spotify::Error::SignedOut) => return Err(Stopped::SignedOut),
        Err(spotify::Error::SlowDown(time)) => {
            tokio::time::sleep(time).await;
            return Ok(None);
        }
        // The speaker cannot be seen now. Look again in a moment.
        Err(_) => {
            wait(Some(now() + LOOK_EVERY), wakes).await;
            return Ok(None);
        }
    };
    match follow(&from, heard.as_ref(), &memory.tries, now()) {
        Followed::Started {
            track,
            duration_ms,
            progress_ms,
        } => Ok(Some(Action::TrackStarted {
            track,
            term: from.term,
            duration_ms,
            progress_ms,
        })),
        Followed::Start => {
            let Some(track) = from.wanted else {
                // The speaker is on a track the party took out, and nothing
                // else waits.
                let _ = speaker.pause().await;
                wait(None, wakes).await;
                return Ok(None);
            };
            let duration_ms = start(speaker, &track).await?;
            Ok(Some(Action::TrackStarted {
                track,
                term: from.term,
                duration_ms,
                progress_ms: 0,
            }))
        }
        Followed::Skip { to } => {
            let failed = speaker.next().await.is_err();
            let tried = Tried {
                failed,
                skipped_at: Some(now()),
            };
            memory.tries.insert(to, tried);
            Ok(None)
        }
        Followed::Look { at } => {
            wait(Some(at), wakes).await;
            Ok(None)
        }
    }
}

/// Waits until a time, in microseconds, or until something wakes the loop.
async fn wait(until: Option<u64>, wakes: &mut Wakes) {
    let timer = async {
        match until {
            Some(until) => {
                tokio::time::sleep(Duration::from_micros(until.saturating_sub(now()))).await;
            }
            None => std::future::pending().await,
        }
    };
    tokio::select! {
        () = timer => {}
        // An error means the party was dropped: nothing to play for.
        party = wakes.party.changed() => if party.is_err() {
            std::future::pending::<()>().await;
        },
        // With nobody left to say it, this device stays as it was.
        Ok(()) = wakes.away.changed() => {}
    }
}

/// Starts a track and says how long it is.
///
/// A track Spotify does not know is recorded as started with no length, so
/// the party moves on to the next one and does not stall on it.
async fn start(speaker: &impl Speaker, track: &TrackId) -> Result<u32, Stopped> {
    loop {
        let started = async {
            let duration_ms = speaker.duration_ms(track).await?;
            speaker.play(track).await?;
            Ok(duration_ms)
        };
        match started.await {
            Ok(duration_ms) => return Ok(duration_ms),
            Err(spotify::Error::SlowDown(wait)) => tokio::time::sleep(wait).await,
            Err(spotify::Error::SignedOut) => return Err(Stopped::SignedOut),
            Err(spotify::Error::NoDevice) => return Err(Stopped::NoDevice),
            Err(spotify::Error::Unreachable(error)) => return Err(Stopped::Offline(error)),
            Err(spotify::Error::Refused(why)) => return Err(Stopped::Refused(why)),
            Err(spotify::Error::Unexpected(
                reqwest::StatusCode::NOT_FOUND | reqwest::StatusCode::BAD_REQUEST,
            )) => return Ok(0),
            Err(spotify::Error::Unexpected(status)) => return Err(Stopped::Spotify(status)),
        }
    }
}

#[cfg(test)]
mod tests;
