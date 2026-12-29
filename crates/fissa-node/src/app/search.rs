//! Searching Spotify through another member.
//!
//! A member who is not signed in to Spotify cannot search it. So their
//! device **asks** the party, and a member who is signed in searches for
//! them and **answers**. Asks and answers travel on a gossip topic named
//! after the party. Nothing of it is written to a log, and a device only
//! hears what is said while it is in the party.
//!
//! - **Signed.** Every message carries its sender's key and their
//!   signature over the party and the message. A device answers only a
//!   member who is here, and believes only an answer from one. A device on
//!   the network that did not join cannot make a member search for it.
//! - **Who answers.** The host answers at once. The player waits a moment,
//!   every other member a little longer, each by their own key, and they
//!   answer only if they heard no answer by then. The asker takes the first
//!   answer and ignores the rest.
//! - **Limited.** A device answers a member a fixed number of asks in a
//!   while. Past that it says so and does not search.
//! - **Repeated.** Gossip can lose a message, so the asker says its ask
//!   again every second until an answer comes. A device searches once for
//!   an ask and says its answer again when the ask is repeated.
//! - **Over links too.** A member reached only over a link (see
//!   [`crate::link`]) is not on the gossip topic. So a device says what it
//!   says on its links as well, and passes a member's message on from the
//!   network to its links and from its links to the network.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

use fissa_core::{Party, TrackId};
use futures_util::StreamExt;
use p2panda_core::{Hash, Signature, SigningKey, Topic, VerifyingKey};
use p2panda_net::gossip::{GossipHandle, DEFAULT_MAX_MESSAGE_SIZE};
use serde::{Deserialize, Serialize};
use tokio::sync::{broadcast, oneshot};
use tokio::task::JoinHandle;

use super::nearby::{COVERS, COVER_LENGTH, MOST_ARTISTS, TRACK_LENGTH};
use super::{locked, AppError, SignIn};
use crate::node::{self, Fissa, Node};
use crate::spotify::Track;

/// How long an asker waits for an answer before it gives up.
pub(super) const GIVE_UP_AFTER: Duration = Duration::from_secs(5);

/// How often an asker says its ask again while no answer came.
const ASK_EVERY: Duration = Duration::from_secs(1);

/// How many asks of one member a device answers within [`WINDOW`]. Enough
/// for someone who types and waits, a letter at a time.
pub(super) const ASKS: usize = 20;
const WINDOW: Duration = Duration::from_secs(30);

/// How long the player waits before it answers, and how long every other
/// member waits at least. The host does not wait.
const PLAYER_WAITS: Duration = Duration::from_millis(300);
const OTHERS_WAIT: Duration = Duration::from_millis(600);

/// The members who are neither host nor player spread their turns over
/// this long, so they do not all search at once.
const SPREAD: Duration = Duration::from_millis(1_000);

/// The most characters of a query. Longer asks are dropped.
const QUERY_LENGTH: usize = 200;

/// The most characters of the name of an ask.
const ID_LENGTH: usize = 64;

/// How long a device remembers an ask it heard, and how many it remembers.
/// Much longer than an asker waits, so an ask is not searched twice.
const REMEMBER_FOR: Duration = Duration::from_secs(60);
const MOST_ASKS: usize = 256;

/// What the signature of a message starts with, so it cannot be mistaken
/// for a signature of anything else this key signs.
const SIGNED_AS: &[u8] = b"fissa/search/1";

const KEY: usize = 32;
const SIGNATURE: usize = 64;

/// A track in an answer: the shape the app has for a search result.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Found {
    id: String,
    name: String,
    artists: Vec<String>,
    image: Option<String>,
    duration_ms: u32,
    #[serde(default)]
    explicit: bool,
}

impl Found {
    /// A track with its texts no longer than a screen shows, and no cover
    /// that is not Spotify's. Done to what is said and again to what is
    /// heard.
    fn fitted(self) -> Self {
        let cut = |text: String| -> String { text.chars().take(TRACK_LENGTH).collect() };
        Self {
            id: cut(self.id),
            name: cut(self.name),
            artists: self
                .artists
                .into_iter()
                .take(MOST_ARTISTS)
                .map(cut)
                .collect(),
            image: self
                .image
                .filter(|image| image.starts_with(COVERS) && image.len() <= COVER_LENGTH),
            duration_ms: self.duration_ms,
            explicit: self.explicit,
        }
    }
}

impl From<Track> for Found {
    fn from(track: Track) -> Self {
        Self {
            id: track.id.0,
            name: track.name,
            artists: track.artists,
            image: track.images.into_iter().next(),
            duration_ms: track.duration_ms,
            explicit: track.explicit,
        }
    }
}

impl From<Found> for Track {
    fn from(found: Found) -> Self {
        Self {
            id: TrackId(found.id),
            name: found.name,
            artists: found.artists,
            duration_ms: found.duration_ms,
            images: found.image.into_iter().collect(),
            explicit: found.explicit,
        }
    }
}

/// What a device says on the party's search topic.
///
/// `at` is the sender's clock, in microseconds. It makes a message that is
/// said again a new one, which the network would otherwise drop.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "say", rename_all = "snake_case")]
enum Said {
    /// Search for this, please.
    Ask { id: String, at: u64, query: String },
    /// What Spotify found for the ask.
    Found {
        id: String,
        at: u64,
        tracks: Vec<Found>,
    },
    /// The asker asks too much: nothing was searched.
    SlowDown { id: String, at: u64 },
}

/// The channel of a link that asks and answers are said on.
const ON_LINKS: u8 = 1;

/// A message as it is sent: the sender's key, their signature, the message.
/// The signature is over the party and the message, so a message cannot be
/// carried into another party.
///
/// The network carries no message over a fixed size, so an answer that is
/// too long goes with fewer tracks.
fn sealed(key: &SigningKey, party: &Topic, mut said: Said) -> Option<Vec<u8>> {
    loop {
        let body = serde_json::to_vec(&said).ok()?;
        if KEY + SIGNATURE + body.len() <= DEFAULT_MAX_MESSAGE_SIZE {
            let signature = key.sign(&signed(party, &body));
            let mut bytes = key.verifying_key().as_bytes().to_vec();
            bytes.extend_from_slice(&signature.to_bytes());
            bytes.extend_from_slice(&body);
            return Some(bytes);
        }
        match &mut said {
            Said::Found { tracks, .. } if !tracks.is_empty() => tracks.pop(),
            _ => return None,
        };
    }
}

/// Reads a message and says who signed it. `None` for anything that is not
/// a message its sender signed for this party.
fn opened(party: &Topic, bytes: &[u8]) -> Option<(VerifyingKey, Said)> {
    let (key, rest) = bytes.split_first_chunk::<KEY>()?;
    let (signature, body) = rest.split_first_chunk::<SIGNATURE>()?;
    let by = VerifyingKey::from_bytes(key).ok()?;
    if !by.verify(&signed(party, body), &Signature::from_bytes(signature)) {
        return None;
    }
    Some((by, serde_json::from_slice(body).ok()?))
}

fn signed(party: &Topic, body: &[u8]) -> Vec<u8> {
    [SIGNED_AS, party.as_bytes().as_slice(), body].concat()
}

/// The topic the members of a party ask and answer on.
pub(super) fn topic(party: &Topic) -> Topic {
    let mut name = b"search/".to_vec();
    name.extend_from_slice(party.as_bytes());
    Topic::from(*Hash::digest(name).as_bytes())
}

/// Whether this key is a member who is at the party now.
fn here(party: &Party, key: &VerifyingKey) -> bool {
    party.member(key).is_some_and(|member| member.here)
}

/// How long a device waits before it answers an ask: its turn.
fn turn(party: &Party, me: &VerifyingKey, ask: &str) -> Duration {
    if party.host.member == *me {
        return Duration::ZERO;
    }
    if party
        .player
        .as_ref()
        .is_some_and(|player| player.member == *me)
    {
        return PLAYER_WAITS;
    }
    // By key and ask, so it is not always the same member who searches.
    let mut name = me.as_bytes().to_vec();
    name.extend_from_slice(ask.as_bytes());
    let lot = u32::from(Hash::digest(name).as_bytes()[0]);
    OTHERS_WAIT + SPREAD * lot / 255
}

/// What an asker is told.
enum Reply {
    Found(Vec<Track>),
    SlowDown,
}

/// What a device did about an ask it heard.
enum Served {
    /// It waits for its turn, or is searching.
    Working,
    /// It said this, and says it again when the ask is repeated.
    Answered(Said),
    /// Someone else answered, or the search failed: nothing more to do.
    Left,
}

/// The asks a device heard, and when each member asked.
#[derive(Default)]
struct Desk {
    asks: BTreeMap<(VerifyingKey, String), (Served, Instant)>,
    /// When each member's asks of the last while were first heard.
    rate: BTreeMap<VerifyingKey, Vec<Instant>>,
}

impl Desk {
    fn sweep(&mut self) {
        self.asks.retain(|_, (_, at)| at.elapsed() < REMEMBER_FOR);
        self.rate.retain(|_, asked| {
            asked.retain(|at| at.elapsed() < WINDOW);
            !asked.is_empty()
        });
    }

    /// Counts an ask of a member, and says whether it is one too many.
    fn too_many(&mut self, by: VerifyingKey) -> bool {
        let asked = self.rate.entry(by).or_default();
        asked.push(Instant::now());
        asked.len() > ASKS
    }
}

struct Shared {
    key: SigningKey,
    /// The party's own topic: every message is signed for it.
    party: Topic,
    handle: GossipHandle,
    fissa: Weak<Fissa>,
    /// The Spotify sign-in of this device, if it has one: what it answers
    /// with.
    sign_in: Arc<Mutex<Option<SignIn>>>,
    /// This device's own asks that wait for an answer.
    waiting: Mutex<BTreeMap<String, oneshot::Sender<Reply>>>,
    desk: Mutex<Desk>,
    /// Makes each ask of this device a new one.
    asked: AtomicU64,
}

impl Shared {
    async fn say(&self, said: Said) {
        // Best effort: an ask is said again, and so is its answer.
        if let Some(bytes) = sealed(&self.key, &self.party, said) {
            if let Some(fissa) = self.fissa.upgrade() {
                fissa.say_on_links(ON_LINKS, &bytes);
            }
            let _ = self.handle.publish(bytes).await;
        }
    }

    /// The party, and who this device is in it. `None` once the device let
    /// the party go.
    fn party(&self) -> Option<(Party, VerifyingKey)> {
        let fissa = self.fissa.upgrade()?;
        Some((fissa.party(), fissa.me()))
    }

    /// Takes in what another device said. Anything that is not a signed
    /// message of a member who is here is dropped. Returns whether it was
    /// one: only those are passed on.
    fn hear(self: &Arc<Self>, bytes: &[u8]) -> bool {
        let Some((by, said)) = opened(&self.party, bytes) else {
            return false;
        };
        let Some((party, me)) = self.party() else {
            return false;
        };
        if !here(&party, &by) {
            return false;
        }
        match said {
            Said::Ask { id, query, .. } => {
                if query.chars().count() <= QUERY_LENGTH && id.len() <= ID_LENGTH {
                    let turn = turn(&party, &me, &id);
                    self.asked_by(by, id, query, turn);
                }
            }
            Said::Found { id, tracks, .. } => {
                let tracks = tracks
                    .into_iter()
                    .map(|found| found.fitted().into())
                    .collect();
                self.answered(&id, Reply::Found(tracks));
            }
            Said::SlowDown { id, .. } => self.answered(&id, Reply::SlowDown),
        }
        true
    }

    /// Takes in what the network said, and passes it on to the links.
    fn network_said(self: &Arc<Self>, bytes: &[u8]) {
        if self.hear(bytes) {
            if let Some(fissa) = self.fissa.upgrade() {
                fissa.say_on_links(ON_LINKS, bytes);
            }
        }
    }

    /// Takes in what a link said, and passes it on to the network. The
    /// links pass it on among themselves.
    async fn link_said(self: &Arc<Self>, bytes: Vec<u8>) {
        if self.hear(&bytes) {
            let _ = self.handle.publish(bytes).await;
        }
    }

    /// An answer was heard: for an ask of this device, or for one this
    /// device now has no need to answer.
    fn answered(&self, id: &str, reply: Reply) {
        if let Some(waiting) = locked(&self.waiting).remove(id) {
            // The asker may have given up meanwhile.
            let _ = waiting.send(reply);
            return;
        }
        let mut desk = locked(&self.desk);
        let theirs = desk
            .asks
            .iter_mut()
            .find(|((_, ask), _)| ask == id)
            .map(|(_, (served, _))| served);
        if let Some(served @ Served::Working) = theirs {
            *served = Served::Left;
        }
    }

    /// A member asked. A device that is not signed in has nothing to
    /// answer with.
    fn asked_by(self: &Arc<Self>, by: VerifyingKey, id: String, query: String, turn: Duration) {
        if locked(&self.sign_in).is_none() {
            return;
        }
        let ask = (by, id);
        let mut desk = locked(&self.desk);
        desk.sweep();
        let again = match desk.asks.get(&ask) {
            Some((Served::Answered(said), _)) => Some(said.clone()),
            Some(_) => return,
            None if desk.asks.len() >= MOST_ASKS => return,
            None => None,
        };
        let shared = Arc::clone(self);
        if let Some(said) = again {
            drop(desk);
            // Said again with a new time, or the network takes it for the
            // answer it already carried.
            drop(tokio::spawn(async move {
                shared.say(said.at(node::now())).await;
            }));
            return;
        }
        let too_many = desk.too_many(by);
        desk.asks
            .insert(ask.clone(), (Served::Working, Instant::now()));
        drop(desk);
        // Not kept: it ends by itself within seconds.
        drop(tokio::spawn(async move {
            tokio::time::sleep(turn).await;
            let served = shared.answer(&ask, &query, too_many).await;
            if let Some((entry, _)) = locked(&shared.desk).asks.get_mut(&ask) {
                *entry = served;
            }
        }));
    }

    /// Whether this device should still answer an ask: nobody else did.
    fn still_mine(&self, ask: &(VerifyingKey, String)) -> bool {
        matches!(locked(&self.desk).asks.get(ask), Some((Served::Working, _)))
    }

    /// Answers an ask when this device's turn has come.
    async fn answer(&self, ask: &(VerifyingKey, String), query: &str, too_many: bool) -> Served {
        if !self.still_mine(ask) {
            return Served::Left;
        }
        let id = ask.1.clone();
        let said = if too_many {
            Said::SlowDown { id, at: 0 }
        } else {
            let spotify = locked(&self.sign_in)
                .as_ref()
                .map(|sign_in| sign_in.spotify.clone());
            let Some(spotify) = spotify else {
                return Served::Left;
            };
            // A search that fails is left for the next member to try.
            let Ok(tracks) = spotify.search(query).await else {
                return Served::Left;
            };
            let tracks = tracks
                .into_iter()
                .map(|track| Found::from(track).fitted())
                .collect();
            Said::Found { id, at: 0, tracks }
        };
        if !self.still_mine(ask) {
            return Served::Left;
        }
        self.say(said.clone().at(node::now())).await;
        Served::Answered(said)
    }
}

impl Said {
    /// The same message with another time.
    fn at(mut self, now: u64) -> Self {
        match &mut self {
            Self::Ask { at, .. } | Self::Found { at, .. } | Self::SlowDown { at, .. } => *at = now,
        }
        self
    }
}

/// A party's asks and answers on this device. Dropping it stops both.
pub(super) struct Searches {
    shared: Arc<Shared>,
    listener: JoinHandle<()>,
}

impl Drop for Searches {
    fn drop(&mut self) {
        self.listener.abort();
    }
}

impl Searches {
    /// Starts listening for the asks and answers of a party.
    pub(super) async fn open(
        node: &Node,
        key: SigningKey,
        party: Topic,
        fissa: &Arc<Fissa>,
        sign_in: Arc<Mutex<Option<SignIn>>>,
    ) -> Result<Self, node::Error> {
        let handle = node.gossip(topic(&party)).await?;
        let mut said = handle.subscribe();
        let mut on_links = fissa.heard_on_links();
        let shared = Arc::new(Shared {
            key,
            party,
            handle,
            fissa: Arc::downgrade(fissa),
            sign_in,
            waiting: Mutex::default(),
            desk: Mutex::default(),
            asked: AtomicU64::new(0),
        });
        let listener = tokio::spawn({
            let shared = Arc::clone(&shared);
            async move {
                let mut links = true;
                loop {
                    tokio::select! {
                        bytes = said.next() => match bytes {
                            Some(Ok(bytes)) => shared.network_said(&bytes),
                            // This listener fell behind and messages were
                            // dropped. An ask is said again.
                            Some(Err(_)) => {}
                            None => return,
                        },
                        heard = on_links.recv(), if links => match heard {
                            Ok((ON_LINKS, bytes)) => shared.link_said(bytes).await,
                            // Another kind of message, or this listener
                            // fell behind.
                            Ok(_) | Err(broadcast::error::RecvError::Lagged(_)) => {}
                            // The party was let go.
                            Err(broadcast::error::RecvError::Closed) => links = false,
                        },
                    }
                }
            }
        });
        Ok(Self { shared, listener })
    }

    /// Asks the party to search Spotify, and waits for the first answer.
    ///
    /// # Errors
    ///
    /// [`AppError::NotSignedIn`] when no other member is here to ask,
    /// [`AppError::SearchTooFast`] when the member who answered had enough
    /// of this device's asks, and [`AppError::SearchUnanswered`] when nobody
    /// answered in time.
    pub(super) async fn ask(&self, query: &str) -> Result<Vec<Track>, AppError> {
        let shared = &self.shared;
        let (party, me) = shared.party().ok_or(AppError::NotInAParty)?;
        let others = party
            .members
            .iter()
            .any(|member| member.here && member.key != me);
        if !others {
            return Err(AppError::NotSignedIn);
        }
        let query: String = query.chars().take(QUERY_LENGTH).collect();
        let id = shared.new_ask();
        let (answer, mut answered) = oneshot::channel();
        locked(&shared.waiting).insert(id.clone(), answer);
        // Taken off the list again however this ends.
        let _waiting = Waiting { shared, id: &id };

        let gives_up = Instant::now() + GIVE_UP_AFTER;
        loop {
            let ask = Said::Ask {
                id: id.clone(),
                at: node::now(),
                query: query.clone(),
            };
            shared.say(ask).await;
            let left = gives_up.saturating_duration_since(Instant::now());
            match tokio::time::timeout(ASK_EVERY.min(left), &mut answered).await {
                Ok(Ok(Reply::Found(tracks))) => return Ok(tracks),
                Ok(Ok(Reply::SlowDown)) => return Err(AppError::SearchTooFast),
                Ok(Err(_)) => return Err(AppError::SearchUnanswered),
                Err(_) if Instant::now() >= gives_up => return Err(AppError::SearchUnanswered),
                Err(_) => {}
            }
        }
    }
}

impl Shared {
    /// A name for a new ask that no other device comes up with.
    fn new_ask(&self) -> String {
        let count = self.asked.fetch_add(1, Ordering::Relaxed);
        let mut name = self.key.as_bytes().to_vec();
        name.extend_from_slice(&node::now().to_be_bytes());
        name.extend_from_slice(&count.to_be_bytes());
        let mut id = Hash::digest(name).to_hex();
        id.truncate(32);
        id
    }
}

/// An ask of this device on the list of those that wait for an answer.
struct Waiting<'a> {
    shared: &'a Shared,
    id: &'a str,
}

impl Drop for Waiting<'_> {
    fn drop(&mut self) {
        locked(&self.shared.waiting).remove(self.id);
    }
}

#[cfg(test)]
mod tests;
