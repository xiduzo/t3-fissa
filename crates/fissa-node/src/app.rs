//! What the app asks of the node.
//!
//! One `App` per process. Every method is a plain blocking call, so the
//! bridge to the app stays a thin layer: it turns JSON into a call here and
//! the answer back into JSON. The app learns about changes by asking for
//! [`App::version`] and fetching a new [`View`] when the number has moved.

use std::fmt;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::str::FromStr;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use fissa_core::{Action, Party, Roster, TrackId, TrackInfo, Vote};
use p2panda_core::{Hash, SigningKey, Topic, VerifyingKey};
use p2panda_net::iroh_endpoint::IrohConfig;
use serde::Serialize;
use thiserror::Error;
use tokio::runtime::Runtime;
use tokio::task::JoinHandle;

use crate::node::{self, Config, Fissa, Node};
use crate::player::{self, OnSpotify};
use crate::spotify::{self, Spotify, Track};

#[derive(Debug, Error)]
pub enum AppError {
    #[error("the device could not start: {0}")]
    Start(String),
    #[error("this device is not in a party")]
    NotInAParty,
    #[error("this device is not signed in to Spotify")]
    NotSignedIn,
    #[error("that is not a Fissa invite")]
    BadInvite,
    #[error("nothing is playing")]
    NothingPlaying,
    #[error(transparent)]
    Node(#[from] node::Error),
    #[error(transparent)]
    Spotify(#[from] spotify::Error),
}

impl AppError {
    /// A stable name for the app to switch on. The message is for people.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::Start(_) => "start-failed",
            Self::NotInAParty => "not-in-a-party",
            Self::NotSignedIn => "not-signed-in",
            Self::BadInvite => "bad-invite",
            Self::NothingPlaying => "nothing-playing",
            Self::Node(_) => "party-failed",
            Self::Spotify(spotify::Error::SignedOut) => "spotify-signed-out",
            Self::Spotify(_) => "spotify-failed",
        }
    }
}

/// What a guest needs to join: which party, and who started it. Shown as a
/// QR code and sent as a link.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Invite {
    pub topic: Topic,
    pub owner: VerifyingKey,
}

impl fmt::Display for Invite {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "fissa1-{}-{}", self.topic.to_hex(), self.owner.to_hex())
    }
}

impl FromStr for Invite {
    type Err = AppError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let mut parts = text.trim().split('-');
        let (Some("fissa1"), Some(topic), Some(owner), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return Err(AppError::BadInvite);
        };
        Ok(Self {
            topic: topic.parse().map_err(|_| AppError::BadInvite)?,
            owner: owner.parse().map_err(|_| AppError::BadInvite)?,
        })
    }
}

/// Devices only talk to devices with the same network id. This names the
/// network every released app is on. Changing it cuts new apps off from old
/// ones, and changes the Bonjour service name in the app's Info.plist.
const NETWORK: &[u8] = b"fissa/1";

pub struct Settings {
    /// The device's identity, kept by the app in secure storage. `None` on
    /// first launch: a new one is made, and [`App::secret`] returns it.
    pub secret: Option<[u8; 32]>,
    pub network_id: [u8; 32],
    pub bind: IrohConfig,
    pub mdns: bool,
    /// A folder of the app's own, where the device keeps its entries and
    /// which party it is in. `None` keeps both in memory: a restart then
    /// leaves the party.
    pub data: Option<PathBuf>,
}

impl Settings {
    /// What the app runs with: the Fissa network, found over the local
    /// network.
    #[must_use]
    pub fn for_the_app(secret: Option<[u8; 32]>) -> Self {
        Self {
            secret,
            network_id: *Hash::digest(NETWORK).as_bytes(),
            bind: IrohConfig::default(),
            mdns: true,
            data: None,
        }
    }
}

/// A track with how to show it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Shown {
    pub id: String,
    pub name: String,
    pub artists: Vec<String>,
    pub image: Option<String>,
    pub duration_ms: u32,
}

impl Shown {
    fn of(party: &Party, track: &TrackId) -> Self {
        // A track whose adds were all taken back has no info left.
        party.info(track).map_or_else(
            || Self {
                id: track.0.clone(),
                name: track.0.clone(),
                artists: Vec::new(),
                image: None,
                duration_ms: 0,
            },
            |info| Self {
                id: track.0.clone(),
                name: info.name.clone(),
                artists: info.artists.clone(),
                image: info.image.clone(),
                duration_ms: info.duration_ms,
            },
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Waiting {
    pub track: Shown,
    pub added_by: String,
    pub added_by_me: bool,
    pub score: i64,
    pub my_vote: Option<Vote>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Playing {
    pub track: Shown,
    /// The player's clock when it started, in milliseconds since 1970.
    pub started_at_ms: u64,
    pub duration_ms: u32,
    pub skipped: bool,
}

/// Everything a screen shows.
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a separate fact a screen shows"
)]
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    pub version: u64,
    pub me: String,
    pub signed_in: bool,
    /// This device may become the player: its owner said so.
    pub may_play: bool,
    /// `None` when this device is not in a party. The rest is then empty.
    pub invite: Option<String>,
    pub is_host: bool,
    pub points: i64,
    /// The member whose Spotify plays the music.
    pub player: Option<String>,
    pub i_am_the_player: bool,
    /// Why this device stopped playing, if it did. Needs the user.
    pub player_stopped: Option<String>,
    pub now_playing: Option<Playing>,
    pub queue: Vec<Waiting>,
}

struct Joined {
    invite: Invite,
    roster: Roster,
    fissa: Arc<Fissa>,
    player: Option<JoinHandle<()>>,
}

impl Drop for Joined {
    fn drop(&mut self) {
        if let Some(player) = &self.player {
            player.abort();
        }
    }
}

struct SignIn {
    spotify: Spotify,
    device: Option<String>,
}

pub struct App {
    key: SigningKey,
    node: Node,
    joined: Mutex<Option<Joined>>,
    sign_in: Mutex<Option<SignIn>>,
    /// Signing in to search does not make a phone the party's speaker. Its
    /// owner has to say so.
    may_play: AtomicBool,
    /// Why the player loop stopped, shared with the loop's task.
    stopped: Arc<Mutex<Option<String>>>,
    /// Counts changes that are not changes to the party.
    local: Arc<AtomicU64>,
    /// Where the invite of the party this device is in is kept.
    party_file: Option<PathBuf>,
    // Last: the node's tasks run on it, so it has to outlive them.
    runtime: Runtime,
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl App {
    /// Starts the device's network.
    ///
    /// # Errors
    ///
    /// When the network cannot start.
    pub fn start(settings: Settings) -> Result<Self, AppError> {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .thread_name("fissa")
            .build()
            .map_err(|error| AppError::Start(error.to_string()))?;
        let key = settings.secret.map_or_else(SigningKey::generate, |secret| {
            SigningKey::from_bytes(&secret)
        });
        if let Some(folder) = &settings.data {
            std::fs::create_dir_all(folder).map_err(|error| AppError::Start(error.to_string()))?;
        }
        let config = Config {
            network_id: settings.network_id,
            bind: settings.bind,
            mdns: settings.mdns,
            store: settings
                .data
                .as_ref()
                .map(|folder| folder.join("fissa.sqlite")),
        };
        let party_file = settings.data.map(|folder| folder.join("party"));
        let node = runtime
            .block_on(Node::start(key.clone(), config))
            .map_err(|error| AppError::Start(error.to_string()))?;
        let app = Self {
            key,
            node,
            joined: Mutex::new(None),
            sign_in: Mutex::new(None),
            may_play: AtomicBool::new(false),
            stopped: Arc::default(),
            local: Arc::default(),
            party_file,
            runtime,
        };
        // Back into the party the device was in when the app last ran. A file
        // that no longer reads as an invite is not worth failing the start for.
        let kept = app
            .party_file
            .as_ref()
            .and_then(|file| std::fs::read_to_string(file).ok())
            .and_then(|text| text.parse::<Invite>().ok());
        if let Some(invite) = kept {
            app.join(&invite)?;
        }
        Ok(app)
    }

    /// The member this device is.
    #[must_use]
    pub fn me(&self) -> VerifyingKey {
        self.key.verifying_key()
    }

    /// The device's identity, for the app to keep in secure storage.
    #[must_use]
    pub fn secret(&self) -> [u8; 32] {
        *self.key.as_bytes()
    }

    /// Tells the device where a member can be reached, for when it cannot
    /// find them itself: an address from an invite, or from the phone's own
    /// Bonjour browser.
    ///
    /// # Errors
    ///
    /// When the address is refused.
    pub fn know(
        &self,
        peer: VerifyingKey,
        at: impl IntoIterator<Item = SocketAddr>,
    ) -> Result<(), AppError> {
        Ok(self.runtime.block_on(self.node.know(peer, at))?)
    }

    /// Starts a party with this device as its owner.
    ///
    /// # Errors
    ///
    /// When the party cannot be started.
    pub fn host(&self) -> Result<Invite, AppError> {
        let invite = Invite {
            topic: Topic::random(),
            owner: self.me(),
        };
        self.join(&invite)?;
        Ok(invite)
    }

    /// Joins a party, leaving the one this device was in.
    ///
    /// # Errors
    ///
    /// When the party cannot be joined.
    pub fn join(&self, invite: &Invite) -> Result<(), AppError> {
        let roster = Roster::new(invite.owner);
        let fissa = self
            .runtime
            .block_on(self.node.join(invite.topic, roster.clone()))?;
        let mut joined = locked(&self.joined);
        self.retire(joined.take());
        *joined = Some(Joined {
            invite: invite.clone(),
            roster,
            fissa: Arc::new(fissa),
            player: None,
        });
        self.play(joined.as_mut());
        drop(joined);
        if let Some(file) = &self.party_file {
            // Best effort: without the file a restart leaves the party.
            let _ = std::fs::write(file, invite.to_string());
        }
        self.changed();
        Ok(())
    }

    pub fn leave(&self) {
        let left = locked(&self.joined).take();
        self.retire(left);
        if let Some(file) = &self.party_file {
            let _ = std::fs::remove_file(file);
        }
        *locked(&self.stopped) = None;
        self.changed();
    }

    /// Signs this device in to Spotify, so it can search. Call it again with
    /// a fresh token after a refresh.
    ///
    /// `play` says whether this device may become the player; `None` leaves
    /// that as it was. It starts as no.
    pub fn sign_in(&self, access_token: &str, device: Option<String>, play: Option<bool>) {
        if let Some(play) = play {
            self.may_play.store(play, Ordering::Relaxed);
        }
        *locked(&self.sign_in) = Some(SignIn {
            spotify: Spotify::new(access_token),
            device,
        });
        self.play(locked(&self.joined).as_mut());
        self.changed();
    }

    /// Searches Spotify for tracks.
    ///
    /// # Errors
    ///
    /// [`AppError::NotSignedIn`], or what Spotify answered.
    pub fn search(&self, query: &str) -> Result<Vec<Track>, AppError> {
        let spotify = locked(&self.sign_in)
            .as_ref()
            .map(|sign_in| sign_in.spotify.clone())
            .ok_or(AppError::NotSignedIn)?;
        Ok(self.runtime.block_on(spotify.search(query))?)
    }

    /// Adds a track to the queue.
    ///
    /// # Errors
    ///
    /// [`AppError::NotInAParty`], or the party could not store it.
    pub fn add(&self, track: Track) -> Result<(), AppError> {
        let fissa = self.fissa()?;
        let id = track.id;
        let action = Action::AddTrack {
            round: fissa.party().round(&id),
            track: id,
            info: TrackInfo {
                name: track.name,
                artists: track.artists,
                image: track.images.into_iter().next(),
                duration_ms: track.duration_ms,
            },
        };
        self.act(&fissa, action)
    }

    /// Votes on a queued track.
    ///
    /// # Errors
    ///
    /// [`AppError::NotInAParty`], or the party could not store it.
    pub fn vote(&self, track: &str, vote: Vote) -> Result<(), AppError> {
        let fissa = self.fissa()?;
        let track = TrackId(track.to_owned());
        let action = Action::Vote {
            round: fissa.party().round(&track),
            track,
            vote,
        };
        self.act(&fissa, action)
    }

    /// Skips what is playing. Counts only from a host.
    ///
    /// # Errors
    ///
    /// [`AppError::NothingPlaying`] or [`AppError::NotInAParty`].
    pub fn skip(&self) -> Result<(), AppError> {
        let fissa = self.fissa()?;
        let play = fissa
            .party()
            .now_playing()
            .map(|play| play.id)
            .ok_or(AppError::NothingPlaying)?;
        self.act(&fissa, Action::Skip { play })
    }

    /// Moves whenever [`App::view`] may show something new.
    #[must_use]
    pub fn version(&self) -> u64 {
        let party = locked(&self.joined)
            .as_ref()
            .map_or(0, |joined| *joined.fissa.changes().borrow());
        party + self.local.load(Ordering::Relaxed)
    }

    #[must_use]
    pub fn view(&self) -> View {
        let me = self.me();
        let version = self.version();
        let signed_in = locked(&self.sign_in).is_some();
        let may_play = self.may_play.load(Ordering::Relaxed);
        let player_stopped = locked(&self.stopped).clone();
        let joined = locked(&self.joined);
        let Some(joined) = joined.as_ref() else {
            return View {
                version,
                me: me.to_hex(),
                signed_in,
                may_play,
                invite: None,
                is_host: false,
                points: 0,
                player: None,
                i_am_the_player: false,
                player_stopped,
                now_playing: None,
                queue: Vec::new(),
            };
        };
        let party = joined.fissa.party();
        View {
            version,
            me: me.to_hex(),
            signed_in,
            may_play,
            invite: Some(joined.invite.to_string()),
            is_host: joined.roster.is_host(&me),
            points: party.balance(&me),
            player: party.player.as_ref().map(|player| player.member.to_hex()),
            i_am_the_player: party
                .player
                .as_ref()
                .is_some_and(|player| player.member == me),
            player_stopped,
            now_playing: party.now_playing().map(|play| Playing {
                track: Shown::of(&party, &play.track),
                started_at_ms: play.started_at / 1_000,
                duration_ms: play.duration_ms,
                skipped: play.skipped,
            }),
            queue: party
                .queue
                .iter()
                .map(|queued| Waiting {
                    track: Shown::of(&party, &queued.track),
                    added_by: queued.added_by.to_hex(),
                    added_by_me: queued.added_by == me,
                    score: queued.score,
                    my_vote: party.vote(&me, &queued.track),
                })
                .collect(),
        }
    }

    fn fissa(&self) -> Result<Arc<Fissa>, AppError> {
        locked(&self.joined)
            .as_ref()
            .map(|joined| Arc::clone(&joined.fissa))
            .ok_or(AppError::NotInAParty)
    }

    fn act(&self, fissa: &Fissa, action: Action) -> Result<(), AppError> {
        self.runtime.block_on(fissa.act(action))?;
        Ok(())
    }

    /// Keeps [`App::version`] moving forward when a party is left: what the
    /// party counted is added to what the app counts itself.
    fn retire(&self, left: Option<Joined>) {
        if let Some(left) = left {
            let counted = *left.fissa.changes().borrow();
            self.local.fetch_add(counted, Ordering::Relaxed);
        }
    }

    fn changed(&self) {
        self.local.fetch_add(1, Ordering::Relaxed);
    }

    /// Runs the player loop for the party, if this device is signed in and
    /// may play. A loop already running is replaced, so a fresh token takes
    /// effect.
    fn play(&self, joined: Option<&mut Joined>) {
        let Some(joined) = joined else { return };
        if let Some(running) = joined.player.take() {
            running.abort();
        }
        *locked(&self.stopped) = None;
        let sign_in = locked(&self.sign_in);
        let Some(sign_in) = sign_in.as_ref() else {
            return;
        };
        if !self.may_play.load(Ordering::Relaxed) {
            return;
        }
        let speaker = OnSpotify {
            spotify: sign_in.spotify.clone(),
            device: sign_in.device.clone(),
        };
        let fissa = Arc::clone(&joined.fissa);
        let stopped = Arc::clone(&self.stopped);
        let local = Arc::clone(&self.local);
        joined.player = Some(self.runtime.spawn(async move {
            let Err(why) = player::run(&fissa, &speaker, true).await;
            *locked(&stopped) = Some(why.to_string());
            local.fetch_add(1, Ordering::Relaxed);
        }));
    }
}

#[cfg(test)]
mod tests;
