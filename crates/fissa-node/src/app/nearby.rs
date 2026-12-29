//! Parties that can be joined without an invite: the ones this device hears
//! on its network.
//!
//! Every device listens on one gossip topic, the **lobby**. A device in a
//! party says a **beacon** there every few seconds: the party's invite, its
//! name, its host's name, how many members are here and what is playing. A
//! device keeps the newest beacon of each party and forgets a party it has
//! not heard for a while.
//!
//! One member announces a party at a time. The host does while it is there.
//! A guest does only when it has heard nobody else announce the party for
//! a while, so the party stays findable when the host's phone is gone, and
//! twelve phones do not all say the same thing.
//!
//! A beacon is a hint, not a fact. Nobody signs it and nothing checks it
//! against the party. A device on the network can make one up, so:
//!
//! - It can show a party that does not exist, or a real one under another
//!   name, host or track. Joining a made-up party gives an empty party.
//!   Joining a real one gives the real party, whatever the beacon said: the
//!   invite names the party and its owner, and everything in the party is
//!   signed.
//! - It can say a party is over and take it off the list until that party's
//!   next beacon, a few seconds later.
//! - It can fill the list with made-up parties. The list has a fixed size,
//!   so this costs no memory, but it can keep real parties off the list.
//! - It cannot make a device load an address of its choosing: a cover that
//!   is not on Spotify's image host is left out.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::time::{Duration, Instant};

use fissa_core::{Party, NAME_LENGTH};
use futures_util::StreamExt;
use p2panda_core::{Hash, Topic};
use p2panda_net::gossip::{GossipHandle, DEFAULT_MAX_MESSAGE_SIZE};
use serde::{Deserialize, Serialize};
use tokio::runtime::Runtime;
use tokio::task::JoinHandle;

use super::{App, Invite, Nearby, NearbyTrack};
use crate::node::{self, Fissa, Node};

/// How many parties a device keeps. More than one room holds, and small
/// enough that made-up beacons cannot grow it.
const MOST_PARTIES: usize = 32;

/// Covers come from here. Anything else in a beacon is left out.
pub(super) const COVERS: &str = "https://i.scdn.co/";

/// The most characters of a track's name and of an artist's that are kept.
pub(super) const TRACK_LENGTH: usize = 100;

/// The most artists of a track that are kept.
pub(super) const MOST_ARTISTS: usize = 5;

/// The most characters of a cover's address. Spotify's are about 64.
pub(super) const COVER_LENGTH: usize = 200;

/// How often a party is announced and how long it is remembered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Timing {
    /// How long between two beacons of the member who announces a party.
    pub every: Duration,
    /// How long a party stays on the list after its last beacon. Keep it a
    /// few times `every`: a beacon can get lost, and a guest waits up to
    /// three times `every` before it announces for a host that went quiet.
    pub forget_after: Duration,
}

impl Default for Timing {
    fn default() -> Self {
        Self {
            every: Duration::from_secs(3),
            forget_after: Duration::from_secs(15),
        }
    }
}

/// What a device says in the lobby.
///
/// `at` is the sender's clock, in microseconds. Nothing reads it. It is
/// there so that no two beacons are the same bytes: the network drops a
/// message it has carried before, and a party says the same thing every few
/// seconds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "say", rename_all = "snake_case")]
enum Beacon {
    /// A party is going on.
    Here { at: u64, party: Nearby },
    /// A party ended, or its last member went home.
    Over { at: u64, invite: String },
}

impl Beacon {
    fn here(party: Nearby) -> Self {
        Self::Here {
            at: node::now(),
            party,
        }
    }

    fn over(invite: &str) -> Self {
        Self::Over {
            at: node::now(),
            invite: invite.to_owned(),
        }
    }

    /// The beacon as it is sent. The network carries no message over a
    /// fixed size, so a beacon that is too long goes without its track: a
    /// party with no track shown is better than a party not shown.
    fn bytes(mut self) -> Option<Vec<u8>> {
        let bytes = serde_json::to_vec(&self).ok()?;
        if bytes.len() <= DEFAULT_MAX_MESSAGE_SIZE {
            return Some(bytes);
        }
        if let Self::Here { party, .. } = &mut self {
            party.now_playing = None;
        }
        serde_json::to_vec(&self)
            .ok()
            .filter(|bytes| bytes.len() <= DEFAULT_MAX_MESSAGE_SIZE)
    }
}

/// The topic every device of a network listens on for beacons.
fn topic(network_id: &[u8; 32]) -> Topic {
    let mut name = b"nearby/".to_vec();
    name.extend_from_slice(network_id);
    Topic::from(*Hash::digest(name).as_bytes())
}

struct Heard {
    nearby: Nearby,
    at: Instant,
}

struct Shared {
    timing: Timing,
    handle: GossipHandle,
    /// The newest beacon of each party, by invite.
    heard: Mutex<BTreeMap<String, Heard>>,
    /// Moves when the list a screen shows may have changed.
    changed: Arc<AtomicU64>,
}

impl Shared {
    fn heard(&self) -> std::sync::MutexGuard<'_, BTreeMap<String, Heard>> {
        self.heard.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn fresh(&self, heard: &Heard) -> bool {
        heard.at.elapsed() < self.timing.forget_after
    }

    /// Takes in what another device said. Anything that does not read as a
    /// beacon is dropped.
    fn hear(&self, bytes: &[u8]) {
        let Ok(beacon) = serde_json::from_slice::<Beacon>(bytes) else {
            return;
        };
        let mut heard = self.heard();
        let changed = match beacon {
            Beacon::Here { party: said, .. } => {
                let Some(nearby) = checked(said) else { return };
                let known = heard.get(&nearby.invite);
                let news = known.is_none_or(|known| known.nearby != nearby || !self.fresh(known));
                if known.is_none() && heard.len() >= MOST_PARTIES {
                    heard.retain(|_, known| self.fresh(known));
                    if heard.len() >= MOST_PARTIES {
                        return;
                    }
                }
                let at = Instant::now();
                heard.insert(nearby.invite.clone(), Heard { nearby, at });
                news
            }
            Beacon::Over { invite, .. } => heard.remove(&invite).is_some(),
        };
        drop(heard);
        if changed {
            self.changed.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// Forgets the parties that went quiet.
    fn sweep(&self) {
        let mut heard = self.heard();
        let before = heard.len();
        heard.retain(|_, known| self.fresh(known));
        let forgot = heard.len() != before;
        drop(heard);
        if forgot {
            self.changed.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// Whether another device announced this party within `window`.
    fn announced(&self, invite: &str, window: Duration) -> bool {
        self.heard()
            .get(invite)
            .is_some_and(|known| known.at.elapsed() < window)
    }

    async fn say(&self, beacon: Beacon) {
        // Best effort, like every beacon: the next one is seconds away.
        if let Some(bytes) = beacon.bytes() {
            let _ = self.handle.publish(bytes).await;
        }
    }
}

/// A beacon as far as it is believed: an invite that reads as one, and
/// texts no longer than a screen shows. `None` drops the beacon.
fn checked(said: Nearby) -> Option<Nearby> {
    // Written out again, so one party has one spelling.
    let invite = said.invite.parse::<Invite>().ok()?.to_string();
    Some(fitted(Nearby { invite, ..said }))
}

/// A beacon with its texts no longer than a screen shows, and no cover that
/// is not Spotify's. Done to what is said and again to what is heard.
fn fitted(said: Nearby) -> Nearby {
    let cut = |text: String, most: usize| -> String { text.chars().take(most).collect() };
    Nearby {
        invite: said.invite,
        name: cut(said.name, NAME_LENGTH),
        host_name: cut(said.host_name, NAME_LENGTH),
        people: said.people,
        now_playing: said.now_playing.map(|track| NearbyTrack {
            name: cut(track.name, TRACK_LENGTH),
            artists: track
                .artists
                .into_iter()
                .take(MOST_ARTISTS)
                .map(|artist| cut(artist, TRACK_LENGTH))
                .collect(),
            image: track
                .image
                .filter(|image| image.starts_with(COVERS) && image.len() <= COVER_LENGTH),
        }),
    }
}

/// What a member says about their party.
fn beacon_of(party: &Party, invite: &str, now: u64) -> Nearby {
    let playing = party.now_playing().filter(|_| !party.idle(now));
    fitted(Nearby {
        invite: invite.to_owned(),
        name: party.rules.name.clone(),
        host_name: party
            .member(&party.host.member)
            .map(|host| host.name.clone())
            .unwrap_or_default(),
        people: here(party),
        now_playing: playing.and_then(|play| {
            let info = party.info(&play.track)?;
            Some(NearbyTrack {
                name: info.name.clone(),
                artists: info.artists.clone(),
                image: info.image.clone(),
            })
        }),
    })
}

/// How many members are at the party.
fn here(party: &Party) -> u32 {
    let here = party.members.iter().filter(|member| member.here).count();
    u32::try_from(here).unwrap_or(u32::MAX)
}

/// What this device hears in the lobby and says there. Dropping it stops
/// both.
pub(super) struct Lobby {
    topic: Topic,
    shared: Arc<Shared>,
    tasks: Vec<JoinHandle<()>>,
}

impl Drop for Lobby {
    fn drop(&mut self) {
        for task in &self.tasks {
            task.abort();
        }
    }
}

impl Lobby {
    /// Starts listening. `changed` moves whenever the list changes.
    pub(super) async fn start(
        node: &Node,
        network_id: &[u8; 32],
        timing: Timing,
        changed: Arc<AtomicU64>,
    ) -> Result<Self, node::Error> {
        let topic = topic(network_id);
        let handle = node.gossip(topic).await?;
        let mut said = handle.subscribe();
        let shared = Arc::new(Shared {
            timing,
            handle,
            heard: Mutex::default(),
            changed,
        });

        let listener = tokio::spawn({
            let shared = Arc::clone(&shared);
            async move {
                while let Some(bytes) = said.next().await {
                    // An error means this listener fell behind and beacons
                    // were dropped. The next ones are seconds away.
                    if let Ok(bytes) = bytes {
                        shared.hear(&bytes);
                    }
                }
            }
        });
        let sweeper = tokio::spawn({
            let shared = Arc::clone(&shared);
            async move {
                let often = (timing.forget_after / 4).max(Duration::from_millis(1));
                let mut tick = tokio::time::interval(often);
                loop {
                    tick.tick().await;
                    shared.sweep();
                }
            }
        });

        Ok(Self {
            topic,
            shared,
            tasks: vec![listener, sweeper],
        })
    }

    /// The topic of the lobby. Every device of the network listens on it.
    pub(super) const fn topic(&self) -> Topic {
        self.topic
    }

    /// The parties this device hears, apart from the one it is in. The
    /// fullest party comes first.
    pub(super) fn list(&self, mine: Option<&str>) -> Vec<Nearby> {
        let mut list: Vec<Nearby> = self
            .shared
            .heard()
            .values()
            .filter(|known| self.shared.fresh(known) && Some(known.nearby.invite.as_str()) != mine)
            .map(|known| known.nearby.clone())
            .collect();
        list.sort_by(|a, b| (b.people, &a.name, &a.invite).cmp(&(a.people, &b.name, &b.invite)));
        list
    }

    /// Announces a party for as long as this device is in it: until the
    /// last holder of `fissa` lets go.
    pub(super) fn announce(&self, runtime: &Runtime, fissa: &Arc<Fissa>, invite: &Invite) {
        let announcer = Announcer {
            shared: Arc::clone(&self.shared),
            fissa: Arc::downgrade(fissa),
            invite: invite.to_string(),
            patience: patience(self.shared.timing.every, fissa),
        };
        // Not kept: it ends by itself when the party is let go.
        drop(runtime.spawn(announcer.run(fissa.changes())));
    }
}

/// How long a guest waits for someone else to announce the party before it
/// does so itself. Each device waits a little longer or shorter than the
/// next, so they do not all start at once.
fn patience(every: Duration, fissa: &Fissa) -> Duration {
    let me = fissa.me();
    let lot = u32::from(me.as_bytes().first().copied().unwrap_or_default());
    every * 2 + every * lot / 255
}

/// The task that says a party's beacons.
struct Announcer {
    shared: Arc<Shared>,
    fissa: Weak<Fissa>,
    invite: String,
    patience: Duration,
}

impl Announcer {
    async fn run(self, mut changes: tokio::sync::watch::Receiver<u64>) {
        let every = self.shared.timing.every;
        let mut said: Option<(Nearby, Instant)> = None;
        let mut said_over = false;
        // Whether no other member was here when this device last looked.
        let mut alone = false;
        loop {
            changes.borrow_and_update();
            // Read the party without holding on to it, or it could never be
            // let go.
            let Some(party) = self
                .fissa
                .upgrade()
                .map(|fissa| (fissa.me(), fissa.party()))
            else {
                break;
            };
            let (me, party) = party;
            let now = node::now();
            alone = !party
                .members
                .iter()
                .any(|member| member.here && member.key != me);

            if party.over(now) {
                if !said_over {
                    self.shared.say(Beacon::over(&self.invite)).await;
                    said_over = true;
                    said = None;
                }
            } else {
                said_over = false;
                let beacon = beacon_of(&party, &self.invite, now);
                let my_turn =
                    party.host.member == me || !self.shared.announced(&self.invite, self.patience);
                let due = said
                    .as_ref()
                    .is_none_or(|(last, at)| *last != beacon || at.elapsed() >= every);
                // A party with nobody here has nothing to say: its last
                // member is on the way out.
                if my_turn && due && beacon.people > 0 {
                    self.shared.say(Beacon::here(beacon.clone())).await;
                    said = Some((beacon, Instant::now()));
                }
            }

            tokio::select! {
                () = tokio::time::sleep(every) => {}
                // An error means the device let the party go.
                party = changes.changed() => if party.is_err() {
                    break;
                },
            }
        }
        // The device let the party go. If nobody else was here, the party
        // is over for everyone who was looking at it.
        if alone && !said_over {
            self.shared.say(Beacon::over(&self.invite)).await;
        }
    }
}

impl App {
    /// The parties this device can join without an invite.
    pub(super) fn nearby(&self) -> Vec<Nearby> {
        let mine = super::locked(&self.joined)
            .as_ref()
            .map(|joined| joined.invite.to_string());
        self.lobby.list(mine.as_deref())
    }
}

#[cfg(test)]
mod tests;
