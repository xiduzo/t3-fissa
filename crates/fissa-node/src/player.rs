//! The player loop: this device plays the party's music.
//!
//! `fissa_core::step` decides, this loop acts. It asks what to do, does it
//! on Spotify, records it in the party, and asks again. Every device that
//! may play runs the loop: most of the time it waits, and it takes over when
//! the player goes quiet.

use std::convert::Infallible;
use std::future::Future;
use std::time::Duration;

use fissa_core::{step, Action, Step, TrackId};
use thiserror::Error;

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
}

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
/// # Errors
///
/// See [`Stopped`].
pub async fn run(
    fissa: &Fissa,
    speaker: &impl Speaker,
    can_play: bool,
) -> Result<Infallible, Stopped> {
    let me = fissa.me();
    let mut changes = fissa.changes();
    loop {
        // Mark the party as seen before reading it, so a change that lands
        // while this turn is busy wakes the next wait.
        changes.borrow_and_update();
        let action = match step(&fissa.party(), &me, can_play, now()) {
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
                }
            }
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
                wait(Some(until), &mut changes).await;
                continue;
            }
            Step::Wait { until } => {
                wait(until, &mut changes).await;
                continue;
            }
        };
        fissa.act(action).await?;
    }
}

/// Waits until a time, in microseconds, or until the party changes.
async fn wait(until: Option<u64>, changes: &mut tokio::sync::watch::Receiver<u64>) {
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
        party = changes.changed() => if party.is_err() {
            std::future::pending::<()>().await;
        },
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
