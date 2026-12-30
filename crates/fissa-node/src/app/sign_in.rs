//! Keeps a Spotify sign-in good.
//!
//! An access token lasts an hour. The node trades the refresh token for a
//! new one in time, by itself: a phone that plays a party from a pocket has
//! no screen and no JavaScript to do it.
//!
//! Spotify may send a new refresh token with it, and the old one is then
//! dead. The app keeps the tokens in the phone's secure storage, which the
//! node cannot reach. So the node says that they changed
//! ([`super::Glance::sign_in`]), and the app reads them with [`App::keys`]
//! and stores them.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use super::{locked, App};
use crate::node;
use crate::pulse::Pulse;
use crate::spotify::{self, Spotify};

/// A new access token is asked for this long before the old one expires.
const EARLY: Duration = Duration::from_secs(5 * 60);

/// Asked again after this long, when Spotify could not be reached.
const AGAIN: Duration = Duration::from_secs(30);

/// The longest sleep: see `clock::AT_MOST`.
const AT_MOST: Duration = Duration::from_secs(60);

/// What the app keeps of a sign-in.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Keys {
    /// The app at Spotify that the member signed in to. It is no secret.
    pub client_id: String,
    pub access_token: String,
    pub refresh_token: String,
    /// In milliseconds since 1970.
    pub expires_at_ms: u64,
}

/// What came of asking for a new access token.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Renewed {
    Fresh,
    /// Only signing in again helps: the member took the app's access away,
    /// or the refresh token expired or was already traded.
    SignedOut,
    /// Spotify could not be reached. The sign-in is still good.
    Later,
}

/// Counts how often the tokens changed without the app doing it.
#[derive(Clone)]
pub(super) struct Turn {
    count: Arc<AtomicU64>,
    pulse: Pulse,
}

impl Turn {
    pub(super) fn new(pulse: Pulse) -> Self {
        Self {
            count: Arc::default(),
            pulse,
        }
    }

    pub(super) fn now(&self) -> u64 {
        self.count.load(Ordering::Relaxed)
    }

    fn take(&self) {
        self.count.fetch_add(1, Ordering::Relaxed);
        self.pulse.beat();
    }
}

/// One sign-in that is kept good.
pub(super) struct Renewal {
    accounts: String,
    /// The client everyone uses. A new token reaches them through it.
    spotify: Spotify,
    /// `None` once Spotify ended the sign-in.
    keys: Mutex<Option<Keys>>,
    /// Held while Spotify is asked. A refresh token is good once, so a
    /// second request with it would look like a sign-out.
    asking: tokio::sync::Mutex<()>,
    turn: Turn,
}

impl Renewal {
    pub(super) fn new(accounts: &str, spotify: Spotify, keys: Keys, turn: Turn) -> Self {
        Self {
            accounts: accounts.to_owned(),
            spotify,
            keys: Mutex::new(Some(keys)),
            asking: tokio::sync::Mutex::default(),
            turn,
        }
    }

    pub(super) fn keys(&self) -> Option<Keys> {
        locked(&self.keys).clone()
    }

    /// Asks for a new access token now. Who asks while another request is
    /// on its way gets what that one brings.
    pub(super) async fn renew(&self) -> Renewed {
        let before = self.keys();
        let _asking = self.asking.lock().await;
        let Some(keys) = self.keys() else {
            return Renewed::SignedOut;
        };
        if before.is_some_and(|before| before != keys) {
            return Renewed::Fresh;
        }
        let traded =
            spotify::refresh_at(&self.accounts, &keys.client_id, &keys.refresh_token).await;
        match traded {
            Ok(tokens) => {
                self.spotify.renewed(&tokens.access_token);
                let expires_at_ms = node::now() / 1_000 + tokens.expires_in * 1_000;
                *locked(&self.keys) = Some(Keys {
                    client_id: keys.client_id,
                    access_token: tokens.access_token,
                    refresh_token: tokens.refresh_token.unwrap_or(keys.refresh_token),
                    expires_at_ms,
                });
                self.turn.take();
                Renewed::Fresh
            }
            Err(spotify::Error::SignedOut) => {
                *locked(&self.keys) = None;
                self.turn.take();
                Renewed::SignedOut
            }
            Err(_) => Renewed::Later,
        }
    }

    /// Asks for a new token each time the old one is about to expire, until
    /// Spotify ends the sign-in.
    pub(super) async fn run(self: Arc<Self>) {
        while let Some(keys) = self.keys() {
            let due = keys
                .expires_at_ms
                .saturating_sub(u64::try_from(EARLY.as_millis()).unwrap_or(0));
            let left = Duration::from_millis(due.saturating_sub(node::now() / 1_000));
            if left > Duration::ZERO {
                tokio::time::sleep(left.min(AT_MOST)).await;
            } else if self.renew().await == Renewed::Later {
                tokio::time::sleep(AGAIN).await;
            }
        }
    }
}

impl App {
    /// Signs this device in, and keeps the sign-in good from here on. See
    /// [`App::sign_in`] for `device` and `play`.
    pub fn stay_signed_in(&self, keys: Keys, device: Option<String>, play: Option<bool>) {
        self.stay_signed_in_at(spotify::ACCOUNTS, keys, device, play);
    }

    pub(super) fn stay_signed_in_at(
        &self,
        accounts: &str,
        keys: Keys,
        device: Option<String>,
        play: Option<bool>,
    ) {
        let spotify = Spotify::new(&keys.access_token);
        let renewal = Renewal::new(accounts, spotify.clone(), keys, self.turn.clone());
        let renewal = Arc::new(renewal);
        let task = self.runtime.spawn(Arc::clone(&renewal).run());
        self.signed_in_with(spotify, device, play, Some((renewal, task)));
    }

    /// The tokens as they are now, for the app to keep. `None` when nobody
    /// is signed in, or when Spotify ended the sign-in.
    #[must_use]
    pub fn keys(&self) -> Option<Keys> {
        self.renewal().and_then(|renewal| renewal.keys())
    }

    /// Asks Spotify for a new access token now, and starts the player again
    /// with it if this device may play.
    pub fn renew(&self) -> Renewed {
        let Some(renewal) = self.renewal() else {
            return Renewed::SignedOut;
        };
        let renewed = self.runtime.block_on(renewal.renew());
        if renewed == Renewed::Fresh {
            self.play(locked(&self.joined).as_mut());
            self.pulse.beat();
        }
        renewed
    }

    fn renewal(&self) -> Option<Arc<Renewal>> {
        locked(&self.sign_in)
            .as_ref()
            .and_then(super::SignIn::renewal)
    }
}

#[cfg(test)]
mod tests;
