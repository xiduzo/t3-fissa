//! What the app asks of the node.
//!
//! One `App` per process. Every method is a plain blocking call, so the
//! bridge to the app stays a thin layer: it turns JSON into a call here and
//! the answer back into JSON. The app learns about changes from
//! [`App::next_view`], which sleeps until there is something new.

use std::cmp;
use std::fmt;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::str::FromStr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, UNIX_EPOCH};

use fissa_core::{
    Action, Ending, HostAction, Party, Purchase, Refusal, Rules, TrackId, TrackInfo, Vote,
    NAME_LENGTH, PROTOCOL,
};
use p2panda_core::{Hash, SigningKey, Topic, VerifyingKey};
use p2panda_net::iroh_endpoint::IrohConfig;
use thiserror::Error;
use tokio::runtime::Runtime;
use tokio::sync::watch;
use tokio::task::JoinHandle;

use crate::link::Limits;
use crate::node::{self, Config, Fissa, Node};
use crate::player::{self, OnSpotify};
use crate::pulse::Pulse;
use crate::spotify::{self, Account, Device, Playlist, Spotify, Track};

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
    /// The invite has a higher protocol number than this app.
    #[error("that party runs a newer Fissa: update the app to join it")]
    NewerParty,
    /// The invite has a lower protocol number than this app.
    #[error("that party runs an older Fissa: its members have to update first")]
    OlderParty,
    #[error("nothing is playing")]
    NothingPlaying,
    #[error("only the host can do that")]
    NotTheHost,
    #[error("that track is not in the queue")]
    NotQueued,
    #[error("that track is already in the queue")]
    AlreadyQueued,
    #[error("the party is ending: no new tracks")]
    Closing,
    #[error("the host does not allow explicit tracks")]
    Explicit,
    /// `frees_at_ms` is when the member gets a spot back, in milliseconds
    /// since 1970.
    #[error("no spots left this hour")]
    OutOfSpots { frees_at_ms: Option<u64> },
    #[error("that is not a member of this party")]
    NotAMember,
    /// The points do not buy that now. The code says why.
    #[error("that cannot be bought now")]
    CannotBuy(Refusal),
    #[error("that needs a track to buy it for")]
    NoTrack,
    #[error("that duel is not open")]
    DuelClosed,
    #[error("that track is not in the duel")]
    NotInTheDuel,
    /// A member without Spotify asked the party to search, and no member
    /// who is signed in answered in time.
    #[error("nobody at the party answered the search")]
    SearchUnanswered,
    /// A member without Spotify asked the party to search more often than
    /// a member answers.
    #[error("too many searches: wait a moment")]
    SearchTooFast,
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
            Self::NewerParty => "party-is-newer",
            Self::OlderParty => "party-is-older",
            Self::NothingPlaying => "nothing-playing",
            Self::NotTheHost => "not-the-host",
            Self::NotQueued => "not-queued",
            Self::AlreadyQueued => "already-queued",
            Self::Closing => "closing",
            Self::Explicit => "explicit",
            Self::OutOfSpots { .. } => "out-of-spots",
            Self::NotAMember => "not-a-member",
            Self::CannotBuy(why) => why.code(),
            Self::NoTrack => "no-track",
            Self::DuelClosed => "duel-closed",
            Self::NotInTheDuel => "not-in-the-duel",
            Self::SearchUnanswered => "search-unanswered",
            Self::SearchTooFast => "search-too-fast",
            Self::Node(node::Error::NotBack) => "not-back-yet",
            Self::Node(_) => "party-failed",
            Self::Spotify(spotify::Error::SignedOut) => "spotify-signed-out",
            Self::Spotify(_) => "spotify-failed",
        }
    }
}

/// What a guest needs to join: which party, and who started it. Shown as a
/// QR code and sent as a link.
///
/// As text it is `fissa`, the protocol number, a dash, and then the party's
/// topic and its starter's key in hex with a dash between them. Every
/// protocol writes the first three. What follows belongs to the protocol
/// the number names, so an app reads the number first and reads on only
/// when it is its own. An `Invite` is always one of this app's protocol.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Invite {
    pub topic: Topic,
    pub owner: VerifyingKey,
}

impl fmt::Display for Invite {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (topic, owner) = (self.topic.to_hex(), self.owner.to_hex());
        write!(f, "fissa{PROTOCOL}-{topic}-{owner}")
    }
}

impl FromStr for Invite {
    type Err = AppError;

    /// Reads an invite of this app's protocol.
    ///
    /// # Errors
    ///
    /// [`AppError::NewerParty`] or [`AppError::OlderParty`] for an invite
    /// with another protocol number, whatever follows the number.
    /// [`AppError::BadInvite`] for anything else.
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let (number, rest) = text
            .trim()
            .strip_prefix("fissa")
            .and_then(|numbered| numbered.split_once('-'))
            .ok_or(AppError::BadInvite)?;
        if !number.bytes().all(|digit| digit.is_ascii_digit()) {
            return Err(AppError::BadInvite);
        }
        let number: u32 = number.parse().map_err(|_| AppError::BadInvite)?;
        match number.cmp(&PROTOCOL) {
            cmp::Ordering::Greater => return Err(AppError::NewerParty),
            cmp::Ordering::Less => return Err(AppError::OlderParty),
            cmp::Ordering::Equal => {}
        }
        let mut parts = rest.split('-');
        let (Some(topic), Some(owner), None) = (parts.next(), parts.next(), parts.next()) else {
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
/// ones, and changes the Bonjour service name in the app's Info.plist. It
/// does not follow the protocol number: an app has to hear a party to say
/// that it cannot join it.
const NETWORK: &[u8] = b"fissa/1";

/// How long a device keeps a party after the last thing happened in it.
/// See [`Settings::kept_for`].
pub const KEPT_FOR: Duration = Duration::from_secs(30 * 24 * 60 * 60);

/// A player that was given a new access token and is refused within this
/// time was not refused for an old one.
const A_NEW_TOKEN_WORKS: Duration = Duration::from_secs(60);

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
    /// How often a party is announced to the network, and how long a device
    /// remembers one it heard.
    pub nearby: Timing,
    /// How long the device keeps the party it is in after the last thing
    /// happened in it: the recap of a night that ended, or a party nobody
    /// ended and everybody went home from. When the app starts later than
    /// that, the device leaves the party and deletes what it held of it.
    pub kept_for: Duration,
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
            nearby: Timing::default(),
            kept_for: KEPT_FOR,
        }
    }
}

struct Joined {
    invite: Invite,
    fissa: Arc<Fissa>,
    player: Option<JoinHandle<()>>,
    /// Where members without Spotify ask the party to search for them.
    searches: Arc<search::Searches>,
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
    /// What keeps the sign-in good, and the task that does. `None` for an
    /// access token without a refresh token.
    kept: Option<(Arc<Renewal>, JoinHandle<()>)>,
}

impl SignIn {
    fn renewal(&self) -> Option<Arc<Renewal>> {
        self.kept.as_ref().map(|(renewal, _)| Arc::clone(renewal))
    }
}

impl Drop for SignIn {
    fn drop(&mut self) {
        if let Some((_, task)) = &self.kept {
            task.abort();
        }
    }
}

pub struct App {
    key: SigningKey,
    node: Node,
    joined: Mutex<Option<Joined>>,
    /// Shared with the party's searches: a device that is signed in answers
    /// the members who are not.
    sign_in: Arc<Mutex<Option<SignIn>>>,
    /// Signing in to search does not make a phone the party's speaker. Its
    /// owner has to say so.
    may_play: AtomicBool,
    /// Why the player loop stopped, shared with the loop's task.
    stopped: Arc<Mutex<Option<String>>>,
    /// Beats when a view may show something new.
    pulse: Pulse,
    /// Counts the changes of the tokens the app keeps.
    turn: Turn,
    /// The system may stop this app soon: see [`App::set_away`].
    away: watch::Sender<bool>,
    /// Where the invite of the party this device is in is kept.
    party_file: Option<PathBuf>,
    /// Shared with the task that says hello when a device that joined a
    /// party again may write.
    profile: Arc<Mutex<Option<Profile>>>,
    profile_file: Option<PathBuf>,
    /// Where this device hears of parties and announces its own.
    lobby: nearby::Lobby,
    /// What the phone's Bluetooth is asked to do, and the links it carries.
    radio: radio::Radio,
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
        let links = Limits::default();
        let config = Config {
            network_id: settings.network_id,
            bind: settings.bind,
            mdns: settings.mdns,
            links,
            store: settings
                .data
                .as_ref()
                .map(|folder| folder.join("fissa.sqlite")),
        };
        let party_file = settings.data.as_ref().map(|folder| folder.join("party"));
        let profile_file = settings.data.map(|folder| folder.join("profile"));
        let profile = profile_file
            .as_ref()
            .and_then(|file| std::fs::read(file).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok());
        let node = runtime
            .block_on(Node::start(key.clone(), config))
            .map_err(|error| AppError::Start(error.to_string()))?;
        let pulse = node.pulse();
        let lobby = runtime
            .block_on(nearby::Lobby::start(
                &node,
                &settings.network_id,
                settings.nearby,
                pulse.clone(),
            ))
            .map_err(|error| AppError::Start(error.to_string()))?;
        let app = Self {
            radio: radio::Radio::new(key.verifying_key(), links),
            key,
            node,
            joined: Mutex::new(None),
            sign_in: Arc::default(),
            may_play: AtomicBool::new(false),
            stopped: Arc::default(),
            turn: Turn::new(pulse.clone()),
            pulse,
            away: watch::channel(false).0,
            party_file,
            profile: Arc::new(Mutex::new(profile)),
            profile_file,
            lobby,
            runtime,
        };
        // Back into the party the device was in when the app last ran. A file
        // that no longer reads as an invite is not worth failing the start
        // for. Nor is one from before an update that raised the protocol
        // number: that party is left behind.
        let kept = app
            .party_file
            .as_ref()
            .and_then(|file| std::fs::read_to_string(file).ok())
            .and_then(|text| text.parse::<Invite>().ok())
            // What a party held does not stay on the device without end.
            .filter(|invite| !app.outlived(invite, settings.kept_for));
        // Nor does what is left of a party the device is not in: one from
        // before an update, or one the app stopped in the middle of leaving.
        app.forget_all_but(kept.as_ref().map(|invite| invite.topic));
        // And the bytes of what an earlier run deleted and could not take
        // out of the files. Best effort, as then.
        let _ = app.runtime.block_on(app.node.scrub());
        match kept {
            Some(invite) => app.join(&invite)?,
            None => {
                if let Some(file) = &app.party_file {
                    let _ = std::fs::remove_file(file);
                }
            }
        }
        Ok(app)
    }

    /// Whether the last thing in a party happened longer ago than `life`,
    /// by what this device holds of it. Of a party it holds nothing of, the
    /// day it joined counts.
    fn outlived(&self, invite: &Invite, life: Duration) -> bool {
        let now = node::now();
        let Ok(newest) = self.runtime.block_on(self.node.newest(&invite.topic, now)) else {
            return false;
        };
        let joined = || {
            let written = std::fs::metadata(self.party_file.as_ref()?)
                .and_then(|file| file.modified())
                .ok()?;
            let since_epoch = written.duration_since(UNIX_EPOCH).ok()?;
            u64::try_from(since_epoch.as_micros()).ok()
        };
        newest
            .or_else(joined)
            .is_some_and(|at| u128::from(now.saturating_sub(at)) > life.as_micros())
    }

    /// Deletes what the device holds of every party but the one it is in.
    /// Best effort: what stays is tried again at the next start.
    fn forget_all_but(&self, kept: Option<Topic>) {
        self.runtime.block_on(async {
            for topic in self.node.held().await.unwrap_or_default() {
                if Some(topic) != kept {
                    let _ = self.node.forget(topic).await;
                }
            }
        });
    }

    /// Deletes what the device holds of a party it was in until now. Best
    /// effort: what stays is deleted when the app next starts.
    fn forget(&self, fissa: &Fissa, topic: Topic) {
        self.runtime.block_on(async {
            fissa.close().await;
            let _ = self.node.forget(topic).await;
        });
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

    /// The UDP port the device listens on over IPv4, for the app to
    /// announce with the phone's own Bonjour or NSD.
    #[must_use]
    pub const fn port(&self) -> Option<u16> {
        self.node.port()
    }

    /// Tells the device where a member can be reached, for when it cannot
    /// find them itself: an address from an invite, or from the phone's own
    /// Bonjour browser. It replaces what was known of that member: name
    /// every address they have in one call.
    ///
    /// # Errors
    ///
    /// When the address is refused.
    pub fn know(
        &self,
        peer: VerifyingKey,
        at: impl IntoIterator<Item = SocketAddr>,
    ) -> Result<(), AppError> {
        self.runtime.block_on(async {
            self.node.know(peer, at).await?;
            // Every device listens in the lobby, so this one can be met there
            // now, not when discovery gets to it.
            self.node.expect(peer, self.lobby.topic()).await
        })?;
        Ok(())
    }

    /// Says how this member is shown, here and in every party from now on.
    ///
    /// # Errors
    ///
    /// When the party this device is in could not store it.
    pub fn set_profile(&self, name: &str, image: Option<String>) -> Result<(), AppError> {
        let profile = Profile {
            name: name.trim().chars().take(NAME_LENGTH).collect(),
            image,
        };
        if let (Some(file), Ok(json)) = (&self.profile_file, serde_json::to_vec(&profile)) {
            // Best effort: without the file the app asks again next time.
            let _ = std::fs::write(file, json);
        }
        *locked(&self.profile) = Some(profile);
        self.changed();
        match self.fissa() {
            Ok(fissa) => self.hello(&fissa),
            Err(_) => Ok(()),
        }
    }

    /// Starts a party with this device as its host, and names it if asked.
    ///
    /// # Errors
    ///
    /// When the party cannot be started.
    pub fn host(&self, name: Option<&str>) -> Result<Invite, AppError> {
        let invite = Invite {
            topic: Topic::random(),
            owner: self.me(),
        };
        self.join(&invite)?;
        if let Some(name) = name {
            self.set_rules(Rules {
                name: name.trim().chars().take(NAME_LENGTH).collect(),
                ..Rules::default()
            })?;
        }
        Ok(invite)
    }

    /// Joins a party, leaving the one this device was in: what the device
    /// held of that one is deleted, as in [`App::leave`].
    ///
    /// # Errors
    ///
    /// When the party cannot be joined.
    pub fn join(&self, invite: &Invite) -> Result<(), AppError> {
        let announcer = self.lobby.announcer(&invite.to_string());
        let fissa = self.runtime.block_on(async {
            let fissa = self.node.join(invite.topic, invite.owner).await?;
            // The invite names one device that has the party: its starter.
            // The beacon of a party on the list names another: the one that
            // announced it, which is here now when the starter went home.
            // Sync and search start with them now, not when discovery gets
            // to them. Said after the join: sync drops a device that turns
            // up before the topic is set up.
            for device in [Some(invite.owner), announcer].into_iter().flatten() {
                if device != self.me() {
                    self.node.expect_in(device, invite.topic).await?;
                    self.node
                        .expect(device, search::topic(&invite.topic))
                        .await?;
                }
            }
            Ok::<_, node::Error>(fissa)
        })?;
        let fissa = Arc::new(fissa);
        let searches = self.runtime.block_on(search::Searches::open(
            &self.node,
            self.key.clone(),
            invite.topic,
            &fissa,
            Arc::clone(&self.sign_in),
        ))?;
        let mut joined = locked(&self.joined);
        let old = joined.take();
        let gone = old
            .as_ref()
            .filter(|old| old.invite.topic != invite.topic)
            .map(|old| (Arc::clone(&old.fissa), old.invite.topic));
        drop(old);
        *joined = Some(Joined {
            invite: invite.clone(),
            fissa: Arc::clone(&fissa),
            player: None,
            searches: Arc::new(searches),
        });
        self.play(joined.as_mut());
        drop(joined);
        if let Some((fissa, topic)) = gone {
            self.forget(&fissa, topic);
        }
        self.radio.work_for(Some(invite.topic));
        self.lobby.announce(&self.runtime, &fissa, invite);
        // Not kept: it ends by itself when the party is let go.
        drop(
            self.runtime
                .spawn(clock::run(Arc::downgrade(&fissa), self.pulse.clone())),
        );
        if let Some(file) = &self.party_file {
            // Best effort: without the file a restart leaves the party.
            let _ = std::fs::write(file, invite.to_string());
        }
        self.changed();
        if fissa.waits() {
            self.hello_when_back(&fissa);
            return Ok(());
        }
        self.hello(&fissa)
    }

    /// Says hello to the party, unless it already knows this member as they
    /// are shown now. A device that does not write yet says it later: see
    /// [`App::hello_when_back`].
    fn hello(&self, fissa: &Fissa) -> Result<(), AppError> {
        if fissa.waits() {
            return Ok(());
        }
        match hello_of(fissa, &self.profile) {
            Some(hello) => self.act(fissa, hello),
            None => Ok(()),
        }
    }

    /// Says hello as soon as this device may write. It was in the party
    /// before and deleted what it held of it, so it waits for its own
    /// earlier entries first: see [`Fissa::waits`].
    fn hello_when_back(&self, fissa: &Arc<Fissa>) {
        let mut back = fissa.back();
        let fissa = Arc::downgrade(fissa);
        let profile = Arc::clone(&self.profile);
        self.runtime.spawn(async move {
            // An error: the party is gone.
            if back.wait_for(|back| *back).await.is_err() {
                return;
            }
            let Some(fissa) = fissa.upgrade() else {
                return;
            };
            if let Some(hello) = hello_of(&fissa, &profile) {
                // Best effort: the next change of the profile says it too.
                let _ = fissa.act(hello).await;
            }
        });
    }

    /// Leaves the party, and deletes what this device held of it: every
    /// member's entries, with the tracks, names and pictures in them. With
    /// `keep_tracks` false, the tracks this member added leave the queue
    /// too.
    pub fn leave(&self, keep_tracks: bool) {
        let left = locked(&self.joined).take();
        if let Some(left) = &left {
            // Best effort: a device that is cut off leaves without a word.
            if self.act(&left.fissa, Action::Leave { keep_tracks }).is_ok() {
                // Dropping the party stops its sync. Give the goodbye a
                // moment to reach the devices that are connected.
                self.runtime.block_on(async {
                    tokio::time::sleep(Duration::from_millis(250)).await;
                });
            }
        }
        self.radio.work_for(None);
        let gone = left
            .as_ref()
            .map(|left| (Arc::clone(&left.fissa), left.invite.topic));
        drop(left);
        if let Some((fissa, topic)) = gone {
            self.forget(&fissa, topic);
        }
        if let Some(file) = &self.party_file {
            let _ = std::fs::remove_file(file);
        }
        *locked(&self.stopped) = None;
        self.changed();
    }

    /// Signs this device in to Spotify, so it can search, for as long as
    /// this access token lasts. The app uses [`App::stay_signed_in`].
    ///
    /// `play` says whether this device may become the player; `None` leaves
    /// that as it was. It starts as no.
    pub fn sign_in(&self, access_token: &str, device: Option<String>, play: Option<bool>) {
        self.signed_in_with(Spotify::new(access_token), device, play, None);
    }

    fn signed_in_with(
        &self,
        spotify: Spotify,
        device: Option<String>,
        play: Option<bool>,
        kept: Option<(Arc<Renewal>, JoinHandle<()>)>,
    ) {
        if let Some(play) = play {
            self.may_play.store(play, Ordering::Relaxed);
        }
        let mut sign_in = locked(&self.sign_in);
        // Signing in again keeps the speaker that was chosen.
        let device = device.or_else(|| sign_in.as_ref().and_then(|was| was.device.clone()));
        *sign_in = Some(SignIn {
            spotify,
            device,
            kept,
        });
        drop(sign_in);
        self.play(locked(&self.joined).as_mut());
        self.changed();
    }

    /// Signs this device out of Spotify. It stops being a player.
    pub fn sign_out(&self) {
        *locked(&self.sign_in) = None;
        self.may_play.store(false, Ordering::Relaxed);
        self.play(locked(&self.joined).as_mut());
        self.changed();
    }

    /// Signs in to a stand-in for Spotify at another address.
    #[cfg(test)]
    pub(crate) fn sign_in_at(&self, api: &str, access_token: &str) {
        *locked(&self.sign_in) = Some(SignIn {
            spotify: Spotify::at(api, access_token),
            device: None,
            kept: None,
        });
        self.changed();
    }

    fn spotify(&self) -> Result<Spotify, AppError> {
        locked(&self.sign_in)
            .as_ref()
            .map(|sign_in| sign_in.spotify.clone())
            .ok_or(AppError::NotSignedIn)
    }

    /// Who is signed in to Spotify on this device.
    ///
    /// # Errors
    ///
    /// [`AppError::NotSignedIn`], or what Spotify answered.
    pub fn account(&self) -> Result<Account, AppError> {
        Ok(self.runtime.block_on(self.spotify()?.me())?)
    }

    /// The speakers this device's Spotify account can play on.
    ///
    /// # Errors
    ///
    /// [`AppError::NotSignedIn`], or what Spotify answered.
    pub fn devices(&self) -> Result<Vec<Device>, AppError> {
        Ok(self.runtime.block_on(self.spotify()?.devices())?)
    }

    /// Makes this device a player, on the chosen speaker. `None` plays on
    /// whichever speaker Spotify has active.
    ///
    /// # Errors
    ///
    /// [`AppError::NotSignedIn`].
    pub fn play_on(&self, device: Option<String>) -> Result<(), AppError> {
        locked(&self.sign_in)
            .as_mut()
            .ok_or(AppError::NotSignedIn)?
            .device = device;
        self.may_play.store(true, Ordering::Relaxed);
        self.play(locked(&self.joined).as_mut());
        self.changed();
        Ok(())
    }

    /// Searches Spotify for tracks.
    ///
    /// A device that is signed in searches itself. One that is not asks the
    /// party it is in, and a member who is signed in searches for it. That
    /// takes a moment longer, and up to five seconds when nobody answers.
    ///
    /// # Errors
    ///
    /// Signed in: what Spotify answered. Not signed in:
    /// [`AppError::NotSignedIn`] when there is nobody to ask (no party, or
    /// nobody else here), [`AppError::SearchUnanswered`] when nobody answered
    /// in time, [`AppError::SearchTooFast`] when the member who answered had
    /// enough of this device's searches for now.
    pub fn search(&self, query: &str) -> Result<Vec<Track>, AppError> {
        if let Ok(spotify) = self.spotify() {
            return Ok(self.runtime.block_on(spotify.search(query))?);
        }
        let searches = locked(&self.joined)
            .as_ref()
            .map(|joined| Arc::clone(&joined.searches))
            .ok_or(AppError::NotSignedIn)?;
        self.runtime.block_on(searches.ask(query))
    }

    /// Tracks this member plays a lot, for when they have nothing in mind.
    /// What already waits in the queue is left out.
    ///
    /// # Errors
    ///
    /// [`AppError::NotSignedIn`], or what Spotify answered.
    pub fn suggestions(&self) -> Result<Vec<Track>, AppError> {
        let mut tracks = self.runtime.block_on(self.spotify()?.top_tracks())?;
        if let Ok(fissa) = self.fissa() {
            let party = fissa.party();
            tracks.retain(|track| !party.queue.iter().any(|queued| queued.track == track.id));
        }
        Ok(tracks)
    }

    /// This member's Spotify playlists.
    ///
    /// # Errors
    ///
    /// [`AppError::NotSignedIn`], or what Spotify answered.
    pub fn playlists(&self) -> Result<Vec<Playlist>, AppError> {
        Ok(self.runtime.block_on(self.spotify()?.playlists())?)
    }

    /// Adds the tracks of a playlist, as far as the rules let this member.
    /// Says how many were added.
    ///
    /// # Errors
    ///
    /// [`AppError::NotSignedIn`], [`AppError::NotInAParty`], or what Spotify
    /// answered.
    pub fn add_playlist(&self, playlist: &str) -> Result<usize, AppError> {
        self.fissa()?;
        let tracks = self
            .runtime
            .block_on(self.spotify()?.playlist_tracks(playlist))?;
        let mut added = 0;
        for track in tracks {
            match self.add(track) {
                Ok(()) => added += 1,
                Err(AppError::AlreadyQueued | AppError::Explicit) => {}
                Err(AppError::OutOfSpots { .. } | AppError::Closing) => break,
                Err(other) => return Err(other),
            }
        }
        Ok(added)
    }

    /// Adds a track to the queue.
    ///
    /// # Errors
    ///
    /// [`AppError::NotInAParty`]; the rules say no ([`AppError::Closing`],
    /// [`AppError::Explicit`], [`AppError::OutOfSpots`]); the track already
    /// waits ([`AppError::AlreadyQueued`]); or the party could not store it.
    pub fn add(&self, track: Track) -> Result<(), AppError> {
        let fissa = self.fissa()?;
        let party = fissa.party();
        let me = self.me();
        if party.ending.is_some() {
            return Err(AppError::Closing);
        }
        if track.explicit && !party.rules.explicit {
            return Err(AppError::Explicit);
        }
        if party.queue.iter().any(|queued| queued.track == track.id) {
            return Err(AppError::AlreadyQueued);
        }
        // The host fills the queue when the party starts.
        let spots = party.spots(&me, node::now());
        if party.host.member != me && spots.limit > 0 && spots.used >= spots.limit {
            return Err(AppError::OutOfSpots {
                frees_at_ms: spots.frees_at.map(|at| at / 1_000),
            });
        }
        let id = track.id;
        let action = Action::AddTrack {
            round: party.round(&id),
            track: id,
            info: TrackInfo {
                name: track.name,
                artists: track.artists,
                image: track.images.into_iter().next(),
                duration_ms: track.duration_ms,
                explicit: track.explicit,
            },
        };
        self.act(&fissa, action)
    }

    /// Takes a waiting track out of the queue: one's own, or as the host
    /// anyone's.
    ///
    /// # Errors
    ///
    /// [`AppError::NotQueued`], [`AppError::NotTheHost`] for someone else's
    /// track, or [`AppError::NotInAParty`].
    pub fn take_back(&self, track: &str) -> Result<(), AppError> {
        let fissa = self.fissa()?;
        let party = fissa.party();
        let queued = party
            .queue
            .iter()
            .find(|queued| queued.track.0 == track)
            .ok_or(AppError::NotQueued)?;
        if queued.added_by == self.me() {
            self.act(&fissa, Action::RemoveTrack { add: queued.add })
        } else {
            self.as_host(&fissa, HostAction::RemoveTrack { add: queued.add })
        }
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

    /// Asks to spend points. `track` is the waiting track of this member
    /// that it is for; an extra spot needs none.
    ///
    /// The points go, and the purchase counts, once the player says yes:
    /// until then it shows in the view as pending. This checks what the
    /// player will check, so a spend that cannot work fails here.
    ///
    /// # Errors
    ///
    /// [`AppError::NoTrack`], [`AppError::CannotBuy`] with the reason, or
    /// [`AppError::NotInAParty`].
    pub fn spend(&self, what: Buy, track: Option<&str>) -> Result<(), AppError> {
        let fissa = self.fissa()?;
        let party = fissa.party();
        let me = self.me();
        let buys = match (what, track) {
            (Buy::ExtraSpot, _) => Purchase::ExtraSpot,
            (_, None) => return Err(AppError::NoTrack),
            (_, Some(track)) => {
                let track = TrackId(track.to_owned());
                what.of(party.round(&track), track)
            }
        };
        market::may_buy(&party, &me, &buys, node::now()).map_err(AppError::CannotBuy)?;
        self.act(&fissa, Action::Spend { buys })
    }

    /// Picks a track in the duel that is open. A later pick replaces an
    /// earlier one.
    ///
    /// # Errors
    ///
    /// [`AppError::DuelClosed`] when that duel takes no votes,
    /// [`AppError::NotInTheDuel`] or [`AppError::NotInAParty`].
    pub fn duel_vote(&self, duel: &str, pick: &str) -> Result<(), AppError> {
        let fissa = self.fissa()?;
        let party = fissa.party();
        let open = party
            .open_duel()
            .filter(|open| open.id.to_hex() == duel)
            .ok_or(AppError::DuelClosed)?;
        let pick = TrackId(pick.to_owned());
        if pick != open.a && pick != open.b {
            return Err(AppError::NotInTheDuel);
        }
        let duel = open.id;
        self.act(&fissa, Action::DuelVote { duel, pick })
    }

    /// Skips what is playing.
    ///
    /// # Errors
    ///
    /// [`AppError::NothingPlaying`], [`AppError::NotTheHost`] or
    /// [`AppError::NotInAParty`].
    pub fn skip(&self) -> Result<(), AppError> {
        let fissa = self.fissa()?;
        let play = fissa
            .party()
            .now_playing()
            .map(|play| play.id)
            .ok_or(AppError::NothingPlaying)?;
        self.as_host(&fissa, HostAction::Skip { play })
    }

    /// Sets the rules of the party, its name included.
    ///
    /// # Errors
    ///
    /// [`AppError::NotTheHost`] or [`AppError::NotInAParty`].
    pub fn set_rules(&self, rules: Rules) -> Result<(), AppError> {
        let fissa = self.fissa()?;
        self.as_host(&fissa, HostAction::SetRules(rules))
    }

    /// Makes another member the host.
    ///
    /// # Errors
    ///
    /// [`AppError::NotAMember`], [`AppError::NotTheHost`] or
    /// [`AppError::NotInAParty`].
    pub fn hand_over(&self, to: &str) -> Result<(), AppError> {
        let fissa = self.fissa()?;
        let to = member(&fissa.party(), to)?;
        self.as_host(&fissa, HostAction::HandOver { to })
    }

    /// Removes a member from the party. Their tracks and votes go with them.
    ///
    /// # Errors
    ///
    /// [`AppError::NotAMember`], [`AppError::NotTheHost`] or
    /// [`AppError::NotInAParty`].
    pub fn remove(&self, who: &str) -> Result<(), AppError> {
        let fissa = self.fissa()?;
        let member = member(&fissa.party(), who)?;
        self.as_host(&fissa, HostAction::Remove { member })
    }

    /// Starts the end of the party, or with `None` calls it off.
    ///
    /// # Errors
    ///
    /// [`AppError::NotTheHost`] or [`AppError::NotInAParty`].
    pub fn end(&self, how: Option<Ending>) -> Result<(), AppError> {
        let fissa = self.fissa()?;
        self.as_host(&fissa, HostAction::End { how })
    }

    /// Does something only the host may do, under the term this member
    /// holds.
    fn as_host(&self, fissa: &Fissa, does: HostAction) -> Result<(), AppError> {
        let host = fissa.party().host;
        if host.member != self.me() {
            return Err(AppError::NotTheHost);
        }
        let term = host.term;
        self.act(fissa, Action::Host { term, does })
    }

    /// Moves whenever [`App::view`] may show something new.
    #[must_use]
    pub fn version(&self) -> u64 {
        self.pulse.count()
    }

    /// Says whether the system may stop this app soon: an iPhone's does once
    /// the app has left the screen. A player that is away hands its speaker
    /// more tracks ahead, so the music outlives the app.
    pub fn set_away(&self, away: bool) {
        self.away.send_replace(away);
        // The clock of a task stands still while the phone sleeps. On the
        // way back everything that waits for one looks again.
        self.changed();
    }

    #[must_use]
    pub fn view(&self) -> View {
        let me = self.me();
        let outside = View {
            version: self.version(),
            me: me.to_hex(),
            profile: locked(&self.profile).clone(),
            signed_in: locked(&self.sign_in).is_some(),
            may_play: self.may_play.load(Ordering::Relaxed),
            player_stopped: locked(&self.stopped).clone(),
            nearby: self.nearby(),
            ..View::default()
        };
        let (party, invite) = match locked(&self.joined).as_ref() {
            Some(joined) => (joined.fissa.party(), joined.invite.to_string()),
            None => return outside,
        };
        view::inside(outside, invite, &party, &me, node::now())
    }

    /// Takes in what the phone's radio reports. See [`RadioEvent`].
    pub fn radio(&self, event: RadioEvent) {
        match event {
            RadioEvent::State { on } => self.radio.turned(on),
            RadioEvent::Seen { device, tag } => {
                if let Ok(fissa) = self.fissa() {
                    self.radio.seen(&fissa, &device, &tag);
                }
            }
            RadioEvent::Opened {
                link,
                device,
                dialed,
            } => {
                // Outside a party there is nothing to link: the connection
                // stays unknown, and the radio is told to close it when it
                // asks for bytes to send.
                if let Ok(fissa) = self.fissa() {
                    self.radio
                        .opened(&self.runtime, &fissa, link, device, dialed);
                }
            }
            RadioEvent::Closed { link } => self.radio.closed(link),
            RadioEvent::Failed { device } => self.radio.failed(&device),
        }
    }

    /// The next thing the phone's radio is asked to do. Waits up to `wait`
    /// for one. Call it from a thread of its own, in a loop.
    #[must_use]
    pub fn radio_next(&self, wait: Duration) -> Option<Command> {
        self.radio.next_command(wait)
    }

    /// Hands over bytes that arrived on a connection. It waits while the
    /// node is behind, so the radio stops reading and the other phone stops
    /// sending. Returns `false` when the link is over: close the
    /// connection.
    #[must_use]
    pub fn link_received(&self, link: u64, bytes: &[u8]) -> bool {
        let Some(hear) = self.radio.hears(link) else {
            return false;
        };
        self.runtime.block_on(hear.send(bytes.to_vec())).is_ok()
    }

    /// Writes the next bytes for the other phone into `into`, and waits up
    /// to `wait` for some. One thread at a time for each link.
    pub fn link_next(&self, link: u64, into: &mut [u8], wait: Duration) -> Pulled {
        self.radio.next(&self.runtime, link, into, wait)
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

    fn changed(&self) {
        self.pulse.beat();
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
        let pulse = self.pulse.clone();
        let renewal = sign_in.renewal();
        let away = self.away.subscribe();
        joined.player = Some(self.runtime.spawn(async move {
            let mut renewed_at: Option<Instant> = None;
            let why = loop {
                let Err(why) = player::run(&fissa, &speaker, true, away.clone()).await;
                // The phone slept past the end of its access token. A new
                // one is all it takes. When a new one is refused as well,
                // the member has to look.
                let new = renewed_at.is_some_and(|at| at.elapsed() < A_NEW_TOKEN_WORKS);
                match (&why, &renewal) {
                    (player::Stopped::SignedOut, Some(renewal)) if !new => {
                        if renewal.renew().await != Renewed::Fresh {
                            break why;
                        }
                        renewed_at = Some(Instant::now());
                    }
                    _ => break why,
                }
            };
            *locked(&stopped) = Some(why.to_string());
            pulse.beat();
        }));
    }
}

/// The hello a member says to a party, unless the party already knows them
/// as they are shown now.
fn hello_of(fissa: &Fissa, profile: &Mutex<Option<Profile>>) -> Option<Action> {
    let profile = locked(profile).clone().unwrap_or(Profile {
        name: String::new(),
        image: None,
    });
    let known = fissa.party().member(&fissa.me()).is_some_and(|member| {
        member.here && member.name == profile.name && member.image == profile.image
    });
    (!known).then_some(Action::Hello {
        name: profile.name,
        image: profile.image,
    })
}

/// Reads a member's id as the app sends it, and checks they said hello.
fn member(party: &Party, id: &str) -> Result<VerifyingKey, AppError> {
    let key: VerifyingKey = id.parse().map_err(|_| AppError::NotAMember)?;
    party
        .member(&key)
        .map(|member| member.key)
        .ok_or(AppError::NotAMember)
}

mod clock;
mod feed;
mod glance;
mod market;
mod nearby;
mod radio;
mod search;
mod sign_in;
#[cfg(test)]
mod tests;
mod view;

pub use feed::Seen;
pub use market::{
    Buy, Contender, DuelComing, DuelView, Duels, Offer, Pending, Shop, SpendView, Tag,
};
pub use nearby::Timing;
pub use radio::{Command, Pulled, RadioEvent};
pub use sign_in::{Keys, Renewed};
use sign_in::{Renewal, Turn};

pub use glance::{Glance, GlanceParty, GlancePlaying, GlanceTrack};

pub use view::{
    EndingView, HandOver, Nearby, NearbyTrack, Out, Person, Playing, Profile, Protocol, Recap,
    RulesView, Shown, SpotsView, View, Waiting, Won,
};
