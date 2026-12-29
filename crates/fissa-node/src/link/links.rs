//! The links of one party on this device: which are kept, what is passed
//! on to them, and which members the network reaches without one.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use p2panda_core::{Hash, Operation, VerifyingKey};
use p2panda_net::gossip::DEFAULT_MAX_MESSAGE_SIZE;
use p2panda_sync::dedup::DeduplicationBuffer;
use p2panda_sync::ToSync;
use tokio::sync::{broadcast, mpsc, watch};
use tokio::task::AbortHandle;

use super::frame::{self, frame, GOSSIP};
use super::{session, Ended, Limits, Line, Link, Phase, Side, Why};
use crate::node::Shared;

/// How many devices pass a small message on before it stops. A room is a
/// few hops across.
const HOPS: u8 = 3;

/// How many small messages from links wait for a listener that is behind.
const HEARD: usize = 64;

/// What a link hands to the party.
pub(crate) enum Arrived {
    /// An entry that came over the link, on its way into the store.
    Entry {
        link: u64,
        operation: Box<Operation>,
    },
    /// The other side has sent every entry it had when the link opened.
    /// It comes after those entries.
    Synced,
}

/// What orders the links between two devices: the key of the device that
/// opened a link, and the number that device made up for it. Both ends of
/// a link know both, so both order their links the same.
pub(crate) type Rank = (VerifyingKey, [u8; 16]);

/// Whether a link is to be kept over another one to the same member.
///
/// The link the lower key opened is. Each pair of devices then ends up
/// with the link of the same one of them. When one device opened both, the
/// later one is: a device opens a second link because it lost the first,
/// and the other device may not have noticed yet.
fn kept_over(new: &Rank, old: &Rank) -> bool {
    if new.0 == old.0 {
        new.1 > old.1
    } else {
        new.0 < old.0
    }
}

/// The other end of a link, once it proved its key.
struct Proven {
    member: VerifyingKey,
    rank: Rank,
    /// Where new entries for the other side go.
    live: mpsc::Sender<ToSync<Operation>>,
    /// Where frames for the other side go.
    out: mpsc::Sender<Vec<u8>>,
}

struct Open {
    proven: Option<Proven>,
    /// Told to end, and not gone yet.
    leaving: bool,
    orders: mpsc::Sender<Why>,
    task: AbortHandle,
}

/// The members this device syncs with over the network now.
#[derive(Default)]
struct Network {
    /// Who each running sync session is with.
    sessions: BTreeMap<u64, VerifyingKey>,
    /// Since when each of them has had a session.
    since: BTreeMap<VerifyingKey, Instant>,
}

pub(crate) struct Links {
    pub(crate) limits: Limits,
    next: AtomicU64,
    open: Mutex<BTreeMap<u64, Open>>,
    network: Mutex<Network>,
    /// The small messages this device said or passed on lately. None is
    /// passed on twice.
    passed: Mutex<DeduplicationBuffer<Hash>>,
    /// What links said, by channel.
    heard: broadcast::Sender<(u8, Vec<u8>)>,
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Links {
    pub(crate) fn new(limits: Limits) -> Self {
        Self {
            limits,
            next: AtomicU64::new(1),
            open: Mutex::default(),
            network: Mutex::default(),
            passed: Mutex::default(),
            heard: broadcast::channel(HEARD).0,
        }
    }

    /// Starts a link of this party on a stream of bytes.
    pub(crate) fn open(home: &Arc<Shared>, line: Line, side: Side) -> Link {
        let links = &home.links;
        let id = links.next.fetch_add(1, Ordering::Relaxed);
        let (orders, ordered) = mpsc::channel(4);
        let (phase, seen) = watch::channel(Phase::Opening);

        // Held until the task is written down, so the link cannot be gone
        // before it is listed.
        let mut open = locked(&links.open);
        let task = tokio::spawn({
            let home = Arc::clone(home);
            async move {
                let ended = session::run(&home, id, line, side, ordered, &phase).await;
                home.links.gone(id);
                phase.send_replace(Phase::Ended(ended));
            }
        });
        open.insert(
            id,
            Open {
                proven: None,
                leaving: false,
                orders: orders.clone(),
                task: task.abort_handle(),
            },
        );
        drop(open);

        Link {
            id,
            phase: seen,
            orders,
        }
    }

    /// Lists a link under the member at its other end, once they proved
    /// their key.
    ///
    /// # Errors
    ///
    /// Why the link is not kept: there is a better one to the same member,
    /// or the device has as many as it keeps.
    pub(crate) fn admit(
        &self,
        id: u64,
        member: VerifyingKey,
        rank: Rank,
        live: mpsc::Sender<ToSync<Operation>>,
        out: mpsc::Sender<Vec<u8>>,
    ) -> Result<(), Why> {
        let mut open = locked(&self.open);
        // Two links to one member: one stays. Both devices pick the same
        // one, so they do not end one each and stand with none.
        let mut worse = Vec::new();
        for (other, link) in open.iter() {
            let Some(proven) = &link.proven else { continue };
            if *other == id || link.leaving || proven.member != member {
                continue;
            }
            if kept_over(&rank, &proven.rank) {
                worse.push(*other);
            } else {
                return Err(Why::Duplicate);
            }
        }
        for other in &worse {
            if let Some(link) = open.get_mut(other) {
                link.leaving = true;
                let _ = link.orders.try_send(Why::Duplicate);
            }
        }
        let kept = open
            .values()
            .filter(|link| link.proven.is_some() && !link.leaving)
            .count();
        if kept >= self.limits.most {
            return Err(Why::Full);
        }
        let link = open.get_mut(&id).ok_or(Why::Closed)?;
        link.proven = Some(Proven {
            member,
            rank,
            live,
            out,
        });
        Ok(())
    }

    /// Tells a link to end.
    pub(crate) fn order(&self, id: u64, why: Why) {
        if let Some(link) = locked(&self.open).get_mut(&id) {
            link.leaving = true;
            // When this fails the link has been told already.
            let _ = link.orders.try_send(why);
        }
    }

    fn gone(&self, id: u64) {
        locked(&self.open).remove(&id);
    }

    /// Ends every link at once, without a word: the device let the party
    /// go.
    pub(crate) fn close_all(&self) {
        let open = std::mem::take(&mut *locked(&self.open));
        for link in open.into_values() {
            link.task.abort();
        }
    }

    /// The members at the other end of a link now.
    pub(crate) fn members(&self) -> Vec<VerifyingKey> {
        locked(&self.open)
            .values()
            .filter(|link| !link.leaving)
            .filter_map(|link| link.proven.as_ref().map(|proven| proven.member))
            .collect()
    }

    /// Passes new entries on to every link, apart from the one they came
    /// from. A link that is further behind than a device keeps for it is
    /// told to end: the next link starts from what the other side has.
    pub(crate) fn push(&self, entries: &[Operation], except: Option<u64>) {
        let mut open = locked(&self.open);
        for (id, link) in open.iter_mut() {
            let Some(proven) = &link.proven else { continue };
            if Some(*id) == except || link.leaving {
                continue;
            }
            for entry in entries {
                let sent = proven.live.try_send(ToSync::Payload(entry.clone()));
                if matches!(sent, Err(mpsc::error::TrySendError::Full(_))) {
                    link.leaving = true;
                    let _ = link.orders.try_send(Why::Slow);
                    break;
                }
            }
        }
    }

    /// A sync session with a member runs on the network.
    pub(crate) fn on_network(&self, session: u64, member: VerifyingKey) {
        let mut network = locked(&self.network);
        network.sessions.insert(session, member);
        network.since.entry(member).or_insert_with(Instant::now);
    }

    /// A sync session on the network ended.
    pub(crate) fn off_network(&self, session: u64) {
        let mut network = locked(&self.network);
        let Some(member) = network.sessions.remove(&session) else {
            return;
        };
        if !network.sessions.values().any(|other| *other == member) {
            network.since.remove(&member);
        }
    }

    /// The device missed what the network said about its sessions. It
    /// starts again from knowing nobody, which keeps links rather than ends
    /// them.
    pub(crate) fn lost_track_of_the_network(&self) {
        *locked(&self.network) = Network::default();
    }

    /// For how long the network has reached a member, if it does.
    pub(crate) fn reached_for(&self, member: &VerifyingKey) -> Option<Duration> {
        locked(&self.network)
            .since
            .get(member)
            .map(Instant::elapsed)
    }

    /// Says a small message to every link: one of this device, or one it
    /// heard on the network. Nothing is said twice.
    pub(crate) fn say(&self, channel: u8, message: &[u8]) {
        if message.len() > DEFAULT_MAX_MESSAGE_SIZE || !self.first(channel, message) {
            return;
        }
        self.pass(channel, HOPS, message, None);
    }

    /// Takes in a small message a link said. Returns `false` when it is
    /// longer than a device passes on.
    pub(crate) fn hear(&self, from: u64, payload: &[u8]) -> bool {
        let Some((channel, hops, message)) = frame::gossiped(payload) else {
            return false;
        };
        if message.len() > DEFAULT_MAX_MESSAGE_SIZE {
            return false;
        }
        if self.first(channel, message) {
            if hops > 0 {
                self.pass(channel, hops.min(HOPS) - 1, message, Some(from));
            }
            // Fails only when nobody listens.
            let _ = self.heard.send((channel, message.to_vec()));
        }
        true
    }

    /// What links say, by channel, from now on.
    pub(crate) fn listen(&self) -> broadcast::Receiver<(u8, Vec<u8>)> {
        self.heard.subscribe()
    }

    /// Whether this device sees the message for the first time.
    fn first(&self, channel: u8, message: &[u8]) -> bool {
        locked(&self.passed).insert(frame::named(channel, message))
    }

    /// Best effort, like everything that is not stored: a link that is busy
    /// does not get the message.
    fn pass(&self, channel: u8, hops: u8, message: &[u8], except: Option<u64>) {
        let Some(bytes) = frame(GOSSIP, &frame::gossip(channel, hops, message)) else {
            return;
        };
        let open = locked(&self.open);
        for (id, link) in open.iter() {
            let Some(proven) = &link.proven else { continue };
            if Some(*id) != except && !link.leaving {
                let _ = proven.out.try_send(bytes.clone());
            }
        }
    }
}

impl From<Why> for Ended {
    fn from(why: Why) -> Self {
        Self::ours(why)
    }
}
