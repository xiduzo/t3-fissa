//! Spotify's Web API, as far as a party needs it.
//!
//! The app signs the member in (authorization code with PKCE, no client
//! secret) and hands the tokens to the node. The node talks to Spotify
//! directly: there is no server of ours in between.
//!
//! Request shapes follow the Web API reference as read on 28 December 2026.

use std::sync::{Arc, PoisonError, RwLock};
use std::time::Duration;

use fissa_core::TrackId;
use reqwest::{Method, RequestBuilder, Response, StatusCode};
use serde::Deserialize;
use thiserror::Error;

const API: &str = "https://api.spotify.com/v1";
pub(crate) const ACCOUNTS: &str = "https://accounts.spotify.com";

/// An HTTP client that trusts the certificate authorities compiled into the
/// app (Mozilla's list) and uses its own crypto, so it asks nothing of the
/// phone's operating system.
///
/// One per [`Spotify`], not one for the process: a client keeps connections
/// open on the runtime that made them, and must not outlive it.
fn https() -> reqwest::Client {
    let roots = rustls::RootCertStore::from_iter(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    // rustls marks ring as deprecated because it has no post-quantum key
    // exchange. It stays for now: it is what iroh already links, and it
    // builds for iOS and Android with no C toolchain of its own.
    #[expect(deprecated, reason = "see the comment above")]
    let crypto = Arc::new(rustls::crypto::ring::default_provider());
    let tls = rustls::ClientConfig::builder_with_provider(crypto)
        .with_safe_default_protocol_versions()
        .expect("ring supports the default TLS versions")
        .with_root_certificates(roots)
        .with_no_client_auth();
    reqwest::Client::builder()
        .tls_backend_preconfigured(tls)
        .build()
        .expect("a TLS configuration reqwest accepts")
}

/// Spotify returns at most this many search results per request.
pub const SEARCH_LIMIT: u8 = 10;

/// Asks Spotify to answer for the country of the account that is signed in.
/// With a market Spotify says whether a track can be played there
/// (`is_playable`), and puts a recording that can in the place of one that
/// cannot, naming the one that was asked for in `linked_from`. Without one it
/// does neither.
const MARKET: (&str, &str) = ("market", "from_token");

#[derive(Debug, Error)]
pub enum Error {
    /// The access token has expired or was revoked. Refresh it and try again.
    #[error("the Spotify sign-in has expired")]
    SignedOut,
    /// Spotify refused. For the player endpoints this is an account without
    /// Premium.
    #[error("Spotify refused the request: {0}")]
    Refused(String),
    /// No device is playing or was named, so there is nowhere to play.
    #[error("no Spotify device is active")]
    NoDevice,
    #[error("Spotify asks to wait {0:?} before the next request")]
    SlowDown(Duration),
    #[error("Spotify answered {0}")]
    Unexpected(StatusCode),
    #[error("could not reach Spotify: {0}")]
    Unreachable(#[from] reqwest::Error),
}

/// A track as shown in search results and in the queue.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Track {
    pub id: TrackId,
    pub name: String,
    pub artists: Vec<String>,
    pub duration_ms: u32,
    /// Cover art, largest first.
    pub images: Vec<String>,
    pub explicit: bool,
}

/// The account a device is signed in to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Account {
    pub name: String,
    pub image: Option<String>,
    /// Only a Premium account can play. `None` when Spotify does not say
    /// which kind the account is: it left `product` out of some answers in
    /// February 2026, and then only a refused play tells.
    pub premium: Option<bool>,
}

/// One of the account's playlists.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Playlist {
    pub id: String,
    pub name: String,
    pub image: Option<String>,
    pub tracks: u32,
}

/// A speaker Spotify can play on: a phone, a laptop, a Connect speaker.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Device {
    /// Absent for some restricted devices, which cannot be targeted.
    pub id: Option<String>,
    pub name: String,
    pub is_active: bool,
    /// What Spotify calls it: `Speaker`, `TV`, `Smartphone`, `Computer`.
    #[serde(rename = "type", default)]
    pub kind: String,
}

/// What the account is playing right now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Playback {
    pub is_playing: bool,
    pub progress_ms: u32,
    /// The track as it was asked for: Spotify can play another recording in
    /// its place, under another id.
    pub track: Option<TrackId>,
    pub device: Device,
}

/// What a sign-in or a refresh gives.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Tokens {
    pub access_token: String,
    /// Spotify sends a new one on some refreshes. When absent, keep the old.
    pub refresh_token: Option<String>,
    /// Seconds until the access token expires.
    pub expires_in: u64,
}

#[derive(Clone, Debug)]
pub struct Spotify {
    http: reqwest::Client,
    api: String,
    /// Shared by every clone, so a new token reaches a player that runs.
    token: Arc<RwLock<String>>,
}

impl Spotify {
    #[must_use]
    pub fn new(access_token: impl Into<String>) -> Self {
        Self::at(API, access_token)
    }

    /// A client for another address. Tests point this at a local server.
    #[must_use]
    pub fn at(api: impl Into<String>, access_token: impl Into<String>) -> Self {
        Self {
            http: https(),
            api: api.into(),
            token: Arc::new(RwLock::new(access_token.into())),
        }
    }

    /// Goes on with a new access token, here and in every clone.
    pub(crate) fn renewed(&self, access_token: &str) {
        access_token.clone_into(&mut self.token.write().unwrap_or_else(PoisonError::into_inner));
    }

    fn request(&self, method: Method, path: &str) -> RequestBuilder {
        self.http
            .request(method, format!("{}{path}", self.api))
            .bearer_auth(self.token.read().unwrap_or_else(PoisonError::into_inner))
    }

    /// Looks one track up. The player needs its length before it starts it.
    ///
    /// # Errors
    ///
    /// See [`Error`].
    pub async fn track(&self, id: &TrackId) -> Result<Track, Error> {
        let request = self
            .request(Method::GET, &format!("/tracks/{}", id.0))
            .query(&[MARKET]);
        // On this endpoint a 404 is an unknown track, not a missing device.
        let response = answered(request.send().await?)
            .await
            .map_err(|error| match error {
                Error::NoDevice => Error::Unexpected(StatusCode::NOT_FOUND),
                other => other,
            })?;
        let track: wire::Track = response.json().await?;
        Ok(track.into())
    }

    /// Searches for tracks the account can play. A member without a Spotify
    /// account searches through a member who has one.
    ///
    /// # Errors
    ///
    /// See [`Error`].
    pub async fn search(&self, query: &str) -> Result<Vec<Track>, Error> {
        let request = self.request(Method::GET, "/search").query(&[
            ("q", query),
            ("type", "track"),
            ("limit", &SEARCH_LIMIT.to_string()),
            MARKET,
        ]);
        let found: wire::Search = answered(request.send().await?).await?.json().await?;
        Ok(found
            .tracks
            .items
            .into_iter()
            .filter(wire::Track::playable)
            .map(Into::into)
            .collect())
    }

    /// Starts a track now, on `device` or on the active one.
    ///
    /// # Errors
    ///
    /// See [`Error`]. [`Error::NoDevice`] when nothing is active and no
    /// device was named.
    pub async fn play(&self, id: &TrackId, device: Option<&str>) -> Result<(), Error> {
        let mut request = self
            .request(Method::PUT, "/me/player/play")
            .json(&serde_json::json!({ "uris": [uri(id)] }));
        if let Some(device) = device {
            request = request.query(&[("device_id", device)]);
        }
        answered(request.send().await?).await.map(drop)
    }

    /// Adds a track to the account's own queue, on `device` or on the active
    /// one: it plays after the current track. The player does this shortly
    /// before a track ends, so the music carries on if the device then
    /// misses the moment. A track in that queue cannot be taken out again.
    ///
    /// # Errors
    ///
    /// See [`Error`]. [`Error::NoDevice`] when nothing is active.
    pub async fn queue(&self, id: &TrackId, device: Option<&str>) -> Result<(), Error> {
        let mut request = self
            .request(Method::POST, "/me/player/queue")
            .query(&[("uri", uri(id))])
            .header(reqwest::header::CONTENT_LENGTH, 0);
        if let Some(device) = device {
            request = request.query(&[("device_id", device)]);
        }
        answered(request.send().await?).await.map(drop)
    }

    /// Skips to the next track: the first in the account's own queue, if
    /// one is there.
    ///
    /// # Errors
    ///
    /// See [`Error`]. [`Error::NoDevice`] when nothing is active.
    pub async fn next(&self, device: Option<&str>) -> Result<(), Error> {
        let mut request = self
            .request(Method::POST, "/me/player/next")
            .header(reqwest::header::CONTENT_LENGTH, 0);
        if let Some(device) = device {
            request = request.query(&[("device_id", device)]);
        }
        answered(request.send().await?).await.map(drop)
    }

    /// What the account is playing, or `None` when nothing is.
    ///
    /// # Errors
    ///
    /// See [`Error`].
    pub async fn playback(&self) -> Result<Option<Playback>, Error> {
        let request = self.request(Method::GET, "/me/player").query(&[MARKET]);
        let response = answered(request.send().await?).await?;
        if response.status() == StatusCode::NO_CONTENT {
            return Ok(None);
        }
        let playback: wire::Playback = response.json().await?;
        Ok(Some(Playback {
            is_playing: playback.is_playing,
            progress_ms: playback.progress_ms.unwrap_or_default(),
            track: playback.item.and_then(wire::Item::asked_for).map(TrackId),
            device: playback.device,
        }))
    }

    /// Pauses the music. Spotify refuses when it is already paused, which
    /// is what was asked for.
    ///
    /// # Errors
    ///
    /// See [`Error`].
    pub async fn pause(&self) -> Result<(), Error> {
        let request = self
            .request(Method::PUT, "/me/player/pause")
            .header(reqwest::header::CONTENT_LENGTH, 0);
        match answered(request.send().await?).await {
            Ok(_) | Err(Error::Refused(_) | Error::NoDevice) => Ok(()),
            Err(other) => Err(other),
        }
    }

    /// Who is signed in.
    ///
    /// # Errors
    ///
    /// See [`Error`].
    pub async fn me(&self) -> Result<Account, Error> {
        let request = self.request(Method::GET, "/me");
        let me: wire::Me = answered(request.send().await?).await?.json().await?;
        Ok(Account {
            name: me.display_name.unwrap_or_default(),
            image: me.images.into_iter().next().map(|image| image.url),
            premium: me.product.map(|product| product == "premium"),
        })
    }

    /// The account's playlists, as Spotify orders them.
    ///
    /// # Errors
    ///
    /// See [`Error`].
    pub async fn playlists(&self) -> Result<Vec<Playlist>, Error> {
        let request = self
            .request(Method::GET, "/me/playlists")
            .query(&[("limit", "20")]);
        let page: wire::Playlists = answered(request.send().await?).await?.json().await?;
        Ok(page.items.into_iter().flatten().map(Into::into).collect())
    }

    /// The first tracks of a playlist. Episodes, local files and tracks the
    /// account cannot play are left out: they cannot be queued.
    ///
    /// # Errors
    ///
    /// See [`Error`].
    pub async fn playlist_tracks(&self, playlist: &str) -> Result<Vec<Track>, Error> {
        let request = self
            .request(Method::GET, &format!("/playlists/{playlist}/items"))
            .query(&[("limit", "50"), MARKET]);
        let page: wire::Entries = answered(request.send().await?)
            .await
            .map_err(|error| match error {
                Error::NoDevice => Error::Unexpected(StatusCode::NOT_FOUND),
                other => other,
            })?
            .json()
            .await?;
        Ok(page
            .items
            .into_iter()
            .filter_map(|entry| entry.item.or(entry.track))
            .filter(wire::Loose::playable)
            .filter_map(|track| track.try_into().ok())
            .collect())
    }

    /// What the account has played most in the last weeks.
    ///
    /// # Errors
    ///
    /// See [`Error`].
    pub async fn top_tracks(&self) -> Result<Vec<Track>, Error> {
        let request = self
            .request(Method::GET, "/me/top/tracks")
            .query(&[("limit", "20"), ("time_range", "short_term")]);
        let page: wire::Page = answered(request.send().await?).await?.json().await?;
        Ok(page
            .items
            .into_iter()
            .filter(wire::Track::playable)
            .map(Into::into)
            .collect())
    }

    /// The speakers this account can play on.
    ///
    /// # Errors
    ///
    /// See [`Error`].
    pub async fn devices(&self) -> Result<Vec<Device>, Error> {
        let request = self.request(Method::GET, "/me/player/devices");
        let devices: wire::Devices = answered(request.send().await?).await?.json().await?;
        Ok(devices.devices)
    }
}

/// Trades a refresh token for a new access token. No client secret: the app
/// signed in with PKCE.
///
/// # Errors
///
/// [`Error::SignedOut`] when the refresh token is no longer good and the
/// member has to sign in again.
///
/// `accounts` is [`ACCOUNTS`], or a stand-in for it in a test.
pub(crate) async fn refresh_at(
    accounts: &str,
    client_id: &str,
    refresh_token: &str,
) -> Result<Tokens, Error> {
    let response = https()
        .post(format!("{accounts}/api/token"))
        .form(&[
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh_token),
            ("client_id", client_id),
        ])
        .send()
        .await?;
    // Spotify answers 400 `invalid_grant` for a refresh token that expired
    // (they last 180 days), was revoked or was already traded for a new one.
    // Any other 400 is about the app, and signing in again would not help.
    if response.status() == StatusCode::BAD_REQUEST {
        let refused: wire::Refused = response.json().await.unwrap_or_default();
        return Err(if refused.error == "invalid_grant" {
            Error::SignedOut
        } else {
            Error::Unexpected(StatusCode::BAD_REQUEST)
        });
    }
    Ok(answered(response).await?.json().await?)
}

fn uri(id: &TrackId) -> String {
    format!("spotify:track:{}", id.0)
}

/// Turns Spotify's error answers into [`Error`]s.
async fn answered(response: Response) -> Result<Response, Error> {
    let status = response.status();
    match status {
        _ if status.is_success() => Ok(response),
        StatusCode::UNAUTHORIZED => Err(Error::SignedOut),
        StatusCode::FORBIDDEN => Err(Error::Refused(response.text().await.unwrap_or_default())),
        StatusCode::NOT_FOUND => Err(Error::NoDevice),
        StatusCode::TOO_MANY_REQUESTS => {
            let seconds = response
                .headers()
                .get(reqwest::header::RETRY_AFTER)
                .and_then(|value| value.to_str().ok())
                .and_then(|value| value.parse().ok())
                .unwrap_or(1);
            Err(Error::SlowDown(Duration::from_secs(seconds)))
        }
        _ => Err(Error::Unexpected(status)),
    }
}

/// Spotify's JSON, as far as it is read.
mod wire {
    use fissa_core::TrackId;
    use serde::Deserialize;

    #[derive(Deserialize)]
    pub(super) struct Track {
        id: String,
        name: String,
        artists: Vec<Named>,
        duration_ms: u32,
        album: Option<Album>,
        #[serde(default)]
        explicit: bool,
        /// Only sent when a market was asked for.
        #[serde(default)]
        is_playable: Option<bool>,
    }

    impl Track {
        /// Whether the account can play it, as far as Spotify said.
        pub(super) fn playable(&self) -> bool {
            self.is_playable != Some(false)
        }
    }

    /// What the token endpoint answers when it refuses.
    #[derive(Default, Deserialize)]
    pub(super) struct Refused {
        #[serde(default)]
        pub(super) error: String,
    }

    /// An entry of a playlist. A local file has no id, and an entry whose
    /// track Spotify removed has no track at all. Spotify renamed `track` to
    /// `item` in February 2026; both are read.
    #[derive(Deserialize)]
    pub(super) struct Entry {
        #[serde(default)]
        pub(super) item: Option<Loose>,
        #[serde(default)]
        pub(super) track: Option<Loose>,
    }

    #[derive(Deserialize)]
    pub(super) struct Loose {
        id: Option<String>,
        name: Option<String>,
        #[serde(default)]
        artists: Vec<Named>,
        duration_ms: Option<u32>,
        album: Option<Album>,
        #[serde(default)]
        explicit: bool,
        #[serde(default)]
        is_playable: Option<bool>,
    }

    impl Loose {
        pub(super) fn playable(&self) -> bool {
            self.is_playable != Some(false)
        }
    }

    impl TryFrom<Loose> for super::Track {
        type Error = ();

        fn try_from(loose: Loose) -> Result<Self, ()> {
            Ok(Track {
                id: loose.id.ok_or(())?,
                name: loose.name.ok_or(())?,
                artists: loose.artists,
                duration_ms: loose.duration_ms.ok_or(())?,
                album: loose.album,
                explicit: loose.explicit,
                is_playable: loose.is_playable,
            }
            .into())
        }
    }

    #[derive(Deserialize)]
    pub(super) struct Entries {
        pub(super) items: Vec<Entry>,
    }

    #[derive(Deserialize)]
    pub(super) struct Me {
        pub(super) display_name: Option<String>,
        #[serde(default)]
        pub(super) images: Vec<Image>,
        pub(super) product: Option<String>,
    }

    #[derive(Deserialize)]
    pub(super) struct Playlists {
        pub(super) items: Vec<Option<Playlist>>,
    }

    #[derive(Deserialize)]
    pub(super) struct Playlist {
        id: String,
        name: String,
        images: Option<Vec<Image>>,
        /// How many tracks it holds: `items` since February 2026, `tracks`
        /// before.
        #[serde(default)]
        items: Option<Total>,
        #[serde(default)]
        tracks: Option<Total>,
    }

    #[derive(Deserialize)]
    struct Total {
        total: u32,
    }

    impl From<Playlist> for super::Playlist {
        fn from(playlist: Playlist) -> Self {
            Self {
                id: playlist.id,
                name: playlist.name,
                image: playlist
                    .images
                    .and_then(|images| images.into_iter().next())
                    .map(|image| image.url),
                tracks: playlist
                    .items
                    .or(playlist.tracks)
                    .map_or(0, |tracks| tracks.total),
            }
        }
    }

    #[derive(Deserialize)]
    struct Named {
        name: String,
    }

    #[derive(Deserialize)]
    struct Album {
        #[serde(default)]
        images: Vec<Image>,
    }

    #[derive(Deserialize)]
    pub(super) struct Image {
        pub(super) url: String,
    }

    impl From<Track> for super::Track {
        fn from(track: Track) -> Self {
            Self {
                id: TrackId(track.id),
                name: track.name,
                artists: track
                    .artists
                    .into_iter()
                    .map(|artist| artist.name)
                    .collect(),
                duration_ms: track.duration_ms,
                images: track
                    .album
                    .map(|album| album.images.into_iter().map(|image| image.url).collect())
                    .unwrap_or_default(),
                explicit: track.explicit,
            }
        }
    }

    #[derive(Deserialize)]
    pub(super) struct Search {
        pub(super) tracks: Page,
    }

    #[derive(Deserialize)]
    pub(super) struct Page {
        pub(super) items: Vec<Track>,
    }

    #[derive(Deserialize)]
    pub(super) struct Playback {
        pub(super) is_playing: bool,
        pub(super) progress_ms: Option<u32>,
        pub(super) item: Option<Item>,
        pub(super) device: super::Device,
    }

    /// A track or a podcast episode. A local file has no id.
    #[derive(Deserialize)]
    pub(super) struct Item {
        id: Option<String>,
        linked_from: Option<Linked>,
    }

    /// The track that was asked for, when Spotify plays another recording
    /// of it in its place.
    #[derive(Deserialize)]
    struct Linked {
        id: Option<String>,
    }

    impl Item {
        /// The id the track was started or queued under. The player
        /// compares it with the party's, which holds the id that was asked
        /// for.
        pub(super) fn asked_for(self) -> Option<String> {
            self.linked_from.and_then(|linked| linked.id).or(self.id)
        }
    }

    #[derive(Deserialize)]
    pub(super) struct Devices {
        pub(super) devices: Vec<super::Device>,
    }
}

#[cfg(test)]
mod tests;
