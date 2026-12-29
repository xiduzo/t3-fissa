//! A device in the room: it finds the others, and keeps one party in sync
//! with them.
//!
//! There is no relay and no server. Devices reach each other directly, on the
//! same network.
//!
//! What a device holds of a party is in its store until it leaves the party.
//! Then all of it is deleted: see [`Node::forget`].

use std::collections::BTreeMap;
use std::fmt::Display;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use fissa_core::{wire, Action, Op, Party};
use futures_util::StreamExt;
use p2panda_core::operation::AnyOperation;
use p2panda_core::OperationError;
use p2panda_core::{Body, Hash, Operation, SeqNum, SigningKey, Topic, VerifyingKey};
use p2panda_net::addrs::{NodeInfo, TrustedTransportInfo};
use p2panda_net::gossip::GossipHandle;
use p2panda_net::iroh_endpoint::{EndpointAddr, IrohConfig};
use p2panda_net::iroh_mdns::MdnsDiscoveryMode;
use p2panda_net::sync::SyncHandle;
use p2panda_net::utils::from_verifying_key;
use p2panda_net::{AddressBook, Discovery, Endpoint, Gossip, LogSync, MdnsDiscovery};
use p2panda_store::logs::LogStore;
use p2panda_store::topics::TopicStore;
use p2panda_store::{SqliteStore, SqliteStoreBuilder, Transaction};
use p2panda_stream::ingest::{ingest_operation, IngestError, IngestResult, OooBuffer};
use p2panda_sync::protocols::TopicLogSyncEvent;
use thiserror::Error;
use tokio::sync::{broadcast, mpsc, watch};
use tokio::task::JoinHandle;
use tokio::time::Instant;

use crate::link::{Arrived, Limits, Line, Link, Links, Side, Why};

mod left;

use left::{End, Left};

#[derive(Debug, Error)]
pub enum Error {
    #[error("the network did not start: {0}")]
    Network(String),
    #[error("the store failed: {0}")]
    Store(String),
    #[error("the entry could not be written: {0}")]
    Write(String),
    /// This device was in the party before and deleted what it held of it.
    /// It writes again when its own earlier entries are back: see
    /// [`Node::forget`].
    #[error("still getting back into the party: try again in a moment")]
    NotBack,
    #[error("this device left the party")]
    Left,
}

fn store(error: impl Display) -> Error {
    Error::Store(error.to_string())
}

fn network(error: impl Display) -> Error {
    Error::Network(error.to_string())
}

pub struct Config {
    /// Devices only see others with the same id. One id for every Fissa app.
    pub network_id: [u8; 32],
    /// Which addresses and ports to listen on.
    pub bind: IrohConfig,
    /// Announce this device on the local network and look for others.
    pub mdns: bool,
    /// The file that holds every entry this device has. `None` keeps them
    /// in memory: a party then does not survive a restart of the app.
    ///
    /// Next to it, with `left` for its last part, the device keeps where
    /// its own log ended in each party it deleted: see [`Node::forget`].
    pub store: Option<PathBuf>,
    /// How many links a party keeps, and how patient it is with one.
    pub links: Limits,
}

/// A device and its connections. Keep it for as long as the app runs:
/// dropping it stops the network.
pub struct Node {
    key: SigningKey,
    store: SqliteStore,
    /// Whether the store is a file, and not kept in memory.
    on_disk: bool,
    /// Where this device's own log ended in the parties it deleted.
    left: Arc<Left>,
    address_book: AddressBook,
    sync: LogSync<SqliteStore, Topic, ()>,
    /// The UDP port the device listens on over IPv4.
    port: Option<u16>,
    links: Limits,
    // Held only to keep them running.
    _endpoint: Endpoint,
    _mdns: Option<MdnsDiscovery>,
    _discovery: Discovery,
    gossip: Gossip,
}

impl Node {
    /// Starts the device's network.
    ///
    /// # Errors
    ///
    /// When a port cannot be bound or a part of the network fails to start.
    pub async fn start(key: SigningKey, config: Config) -> Result<Self, Error> {
        let store = match &config.store {
            Some(file) => {
                SqliteStoreBuilder::new().database_url(&format!("sqlite://{}", file.display()))
            }
            None => SqliteStoreBuilder::memory(),
        }
        .build()
        .await
        .map_err(store)?;
        let left = Arc::new(Left::open(
            config
                .store
                .as_ref()
                .map(|file| file.with_extension("left")),
        ));
        let address_book = AddressBook::builder()
            .store(store.clone())
            .spawn()
            .await
            .map_err(network)?;
        let endpoint = Endpoint::builder(address_book.clone())
            .network_id(config.network_id)
            .signing_key(key.clone())
            .config(config.bind)
            .spawn()
            .await
            .map_err(network)?;
        let port = endpoint
            .endpoint()
            .await
            .map_err(network)?
            .bound_sockets()
            .into_iter()
            .find(SocketAddr::is_ipv4)
            .map(|socket| socket.port());
        let mdns = if config.mdns {
            // Not the default mode: a passive node does not even listen.
            let mdns = MdnsDiscovery::builder(address_book.clone(), endpoint.clone())
                .mode(MdnsDiscoveryMode::Active)
                .spawn()
                .await
                .map_err(network)?;
            Some(mdns)
        } else {
            None
        };
        let discovery = Discovery::builder(address_book.clone(), endpoint.clone())
            .spawn()
            .await
            .map_err(network)?;
        let gossip = Gossip::builder(address_book.clone(), endpoint.clone())
            .spawn()
            .await
            .map_err(network)?;
        let sync = LogSync::builder(store.clone(), endpoint.clone(), gossip.clone())
            .spawn()
            .await
            .map_err(network)?;

        Ok(Self {
            key,
            store,
            on_disk: config.store.is_some(),
            left,
            address_book,
            sync,
            port,
            links: config.links,
            _endpoint: endpoint,
            _mdns: mdns,
            _discovery: discovery,
            gossip,
        })
    }

    /// This device's identity: the member it is in every party.
    #[must_use]
    pub fn id(&self) -> VerifyingKey {
        self.key.verifying_key()
    }

    /// The UDP port this device listens on over IPv4: where another device
    /// on the network reaches it. The app announces it where the device's
    /// own mDNS cannot.
    #[must_use]
    pub const fn port(&self) -> Option<u16> {
        self.port
    }

    /// Tells the device where another one is, as read from an invite. With
    /// mDNS on, devices on the same network find each other without this.
    ///
    /// What was known about that device before is replaced: name every
    /// address it has in one call.
    ///
    /// # Errors
    ///
    /// When the address book refuses the entry.
    pub async fn know(
        &self,
        peer: VerifyingKey,
        at: impl IntoIterator<Item = SocketAddr>,
    ) -> Result<(), Error> {
        let mut address = EndpointAddr::new(from_verifying_key(peer));
        for socket in at {
            address = address.with_ip_addr(socket);
        }
        let mut info = NodeInfo::new(peer).bootstrap();
        info.update_transports(TrustedTransportInfo::from(address).into())
            .map_err(network)?;
        self.address_book
            .insert_node_info(info)
            .await
            .map(drop)
            .map_err(network)
    }

    /// Says that a device has a party, so that sync with it starts at once.
    /// See [`Node::expect`].
    ///
    /// # Errors
    ///
    /// When the address book refuses the entry.
    pub async fn expect_in(&self, peer: VerifyingKey, party: Topic) -> Result<(), Error> {
        self.expect(peer, sync_membership(party)).await
    }

    /// Says that a device listens on a channel, so that this one joins it
    /// there at once. Without it the two meet when discovery gets to that
    /// device, which is after every device it knows and cannot reach.
    ///
    /// # Errors
    ///
    /// When the address book refuses the entry.
    pub async fn expect(&self, peer: VerifyingKey, on: Topic) -> Result<(), Error> {
        self.address_book.add_topic(peer, on).await.map_err(network)
    }

    /// Opens a channel of small messages to and from every device on the
    /// network that opened the same one. Nothing on it is stored or signed,
    /// and a device only hears what is said while it listens.
    ///
    /// # Errors
    ///
    /// When the channel cannot be opened.
    pub async fn gossip(&self, topic: Topic) -> Result<GossipHandle, Error> {
        self.gossip.stream(topic).await.map_err(network)
    }

    /// What this device already holds of a party, and the last entry of its
    /// own log there: from an earlier join, or from before the app restarted.
    /// Without it, the next action would start the device's log again and
    /// fork it.
    async fn stored(&self, topic: &Topic) -> Result<(State, Option<(SeqNum, Hash)>), Error> {
        let me = self.key.verifying_key();
        let mut state = State::default();
        let mut head: Option<(SeqNum, Hash)> = None;
        let logs: BTreeMap<VerifyingKey, Vec<Topic>> = TopicStore::resolve(&self.store, topic)
            .await
            .map_err(store)?;
        for (author, log_ids) in logs {
            for log_id in log_ids {
                let mut entries = LogStore::<AnyOperation, _, Topic, _, _>::log_entries(
                    &self.store,
                    &author,
                    &log_id,
                    None,
                    None,
                )
                .map_err(store)?;
                while let Some(entry) = entries.next().await {
                    let entry = entry.map_err(store)?;
                    let at = (entry.entry.header.seq_num, entry.entry.hash);
                    if author == me && head.is_none_or(|(seq, _)| at.0 > seq) {
                        head = Some(at);
                    }
                    state.read(&entry.bytes, entry.entry.body.as_ref().map(Body::as_bytes));
                }
            }
        }
        Ok((state, head))
    }

    /// Deletes everything this device holds of a party: every member's log
    /// there, and its own. Call it for a party that is not joined, after
    /// [`Fissa::close`].
    ///
    /// The other devices of the party still hold this device's log. Where
    /// it ended is kept, and nothing else. A later [`Node::join`] of the
    /// same party then waits for the log to come back and goes on from its
    /// end, where a new start would fork it.
    ///
    /// # Errors
    ///
    /// When the end of the log cannot be kept or the store fails. Nothing
    /// is deleted then.
    pub async fn forget(&self, topic: Topic) -> Result<(), Error> {
        let me = self.key.verifying_key();
        let logs: BTreeMap<VerifyingKey, Vec<Topic>> = TopicStore::resolve(&self.store, &topic)
            .await
            .map_err(store)?;
        let mut end: Option<End> = None;
        for log_id in logs.get(&me).into_iter().flatten() {
            let mut entries = LogStore::<AnyOperation, _, Topic, _, _>::log_entries(
                &self.store,
                &me,
                log_id,
                None,
                None,
            )
            .map_err(store)?;
            while let Some(entry) = entries.next().await {
                let entry = entry.map_err(store)?;
                let at = (entry.entry.header.seq_num, entry.entry.hash);
                if end.is_none_or(|(seq, _)| at.0 > seq) {
                    end = Some(at);
                }
            }
        }
        // First: a device that stops between the two still has its log.
        if let Some(end) = end {
            self.left.keep(&topic, end).map_err(store)?;
        }

        let permit = self.store.begin().await.map_err(store)?;
        match self.delete(&topic, &logs).await {
            Ok(()) => self.store.commit(permit).await.map_err(store)?,
            Err(error) => {
                let _ = self.store.rollback(permit).await;
                return Err(error);
            }
        }
        // Best effort. The entries are deleted: when their bytes stay,
        // the next call takes them out, and the app calls at every start.
        let _ = self.scrub().await;
        Ok(())
    }

    /// Takes what was deleted out of the store's files too. A deleted entry
    /// is gone for the store, but its bytes stay in the file until others
    /// are written over them, and in the file next to it that holds the
    /// last writes. This writes the store anew without them and empties
    /// that other file. A store in memory has no files.
    ///
    /// # Errors
    ///
    /// When the store stays busy. The bytes then go at the next call.
    pub async fn scrub(&self) -> Result<(), Error> {
        if !self.on_disk {
            return Ok(());
        }
        let mut tries = 0;
        loop {
            match self.scrub_once().await {
                Ok(()) => return Ok(()),
                Err(error) if tries == SCRUB_TRIES => return Err(error),
                Err(_) => {
                    tries += 1;
                    tokio::time::sleep(SCRUB_AGAIN_AFTER).await;
                }
            }
        }
    }

    async fn scrub_once(&self) -> Result<(), Error> {
        let pool = self.store.pool();
        sqlx::query("VACUUM").execute(pool).await.map_err(store)?;
        // The answer says first whether something still read the file of
        // the last writes. Then it is not emptied.
        let (busy, _, _): (i64, i64, i64) = sqlx::query_as("PRAGMA wal_checkpoint(TRUNCATE)")
            .fetch_one(pool)
            .await
            .map_err(store)?;
        if busy == 0 {
            Ok(())
        } else {
            Err(Error::Store("the store is busy".to_owned()))
        }
    }

    /// Deletes the logs of a party and takes them off its topic. Inside a
    /// transaction: all of it happens or none.
    async fn delete(
        &self,
        topic: &Topic,
        logs: &BTreeMap<VerifyingKey, Vec<Topic>>,
    ) -> Result<(), Error> {
        for (author, log_ids) in logs {
            for log_id in log_ids {
                // Every entry below the highest place a log can have. A log
                // has no gaps, so none gets there.
                LogStore::<AnyOperation, _, Topic, _, _>::prune_entries_tx(
                    &self.store,
                    author,
                    log_id,
                    &SeqNum::MAX,
                )
                .await
                .map_err(store)?;
                TopicStore::<Topic, _, Topic>::remove_tx(&self.store, topic, author, log_id)
                    .await
                    .map_err(store)?;
            }
        }
        Ok(())
    }

    /// The parties this device holds entries of.
    ///
    /// # Errors
    ///
    /// When the store cannot be read.
    pub async fn held(&self) -> Result<Vec<Topic>, Error> {
        // The store reads its topics inside a transaction.
        let permit = self.store.begin().await.map_err(store)?;
        let topics = TopicStore::<Topic, VerifyingKey, Topic>::topics(&self.store).await;
        self.store.commit(permit).await.map_err(store)?;
        topics.map_err(store)
    }

    /// When the newest entry this device holds of a party was written, by
    /// its author's clock in microseconds. `None` when it holds none.
    ///
    /// An entry dated after `before` does not count: a clock that runs
    /// ahead must not make a party look alive for as long as it is ahead.
    ///
    /// # Errors
    ///
    /// When the store cannot be read.
    pub async fn newest(&self, topic: &Topic, before: u64) -> Result<Option<u64>, Error> {
        let (state, _) = self.stored(topic).await?;
        Ok(state
            .ops
            .values()
            .map(|op| op.timestamp)
            .filter(|at| *at <= before)
            .max())
    }

    /// Joins a party and starts syncing it with every device that has it.
    /// `owner` is the member who started it.
    ///
    /// A device that deleted this party before writes nothing in it until
    /// its own log is back: see [`Fissa::waits`].
    ///
    /// # Errors
    ///
    /// When the store cannot be read or sync for the topic cannot be started.
    pub async fn join(&self, topic: Topic, owner: VerifyingKey) -> Result<Fissa, Error> {
        let (state, head) = self.stored(&topic).await?;
        // The end of the log this device deleted, while the store holds
        // less of it.
        let awaited = self
            .left
            .of(&topic)
            .filter(|end| head.is_none_or(|(seq, _)| seq < end.0));
        if awaited.is_none() {
            self.left.drop_for(&topic);
        }
        let (back, _) = watch::channel(awaited.is_none());
        let handle = self.sync.stream(topic, true).await.map_err(network)?;
        let mut events = handle.subscribe().await.map_err(network)?;
        let (changed, _) = watch::channel(0);
        let (arrived, mut from_links) = mpsc::channel(ARRIVING);
        let shared = Arc::new(Shared {
            topic,
            key: self.key.clone(),
            store: self.store.clone(),
            owner,
            handle,
            address_book: self.address_book.clone(),
            state: Mutex::new(state),
            own: tokio::sync::Mutex::new(Own {
                head,
                awaited,
                closed: false,
            }),
            back,
            left: Arc::clone(&self.left),
            changed,
            links: Links::new(self.links),
            arrived,
        });

        let receiver = tokio::spawn({
            let shared = Arc::clone(&shared);
            async move {
                // Entries can arrive ahead of the ones before them. They wait
                // here until their log has no gap. One buffer for the network
                // and the links: an entry from one can fill a gap for the
                // other.
                let early = OooBuffer::new();
                let mut network = true;
                // Whether a device has sent all it had of the party, and
                // when this one stops waiting for the rest of its own log.
                let mut synced = false;
                let mut go_on_at: Option<Instant> = None;
                loop {
                    tokio::select! {
                        event = events.next(), if network => match event {
                            Some(Ok(event)) => synced |= shared.network_said(&early, event).await,
                            // This subscriber fell behind and events were
                            // dropped. The next sync session brings the
                            // entries again.
                            Some(Err(_)) => shared.links.lost_track_of_the_network(),
                            None => network = false,
                        },
                        Some(arrived) = from_links.recv() => match arrived {
                            Arrived::Entry { link, operation } => {
                                shared.take_in(&early, operation, Some(link)).await;
                            }
                            Arrived::Synced => synced = true,
                        },
                        () = until(go_on_at), if go_on_at.is_some() => {
                            shared.go_on().await;
                            go_on_at = None;
                        }
                    }
                    if synced && go_on_at.is_none() && shared.short_of_its_log().await {
                        go_on_at = Some(Instant::now() + PATIENCE);
                    }
                }
            }
        });

        Ok(Fissa {
            shared,
            receiver: Mutex::new(Some(receiver)),
        })
    }
}

/// How many entries from links wait to be stored before the links have to
/// wait.
const ARRIVING: usize = 64;

/// How often [`Node::scrub`] tries again when the store is busy, and how
/// long it waits in between.
const SCRUB_TRIES: u8 = 5;
const SCRUB_AGAIN_AFTER: Duration = Duration::from_millis(100);

/// How long a device that joined a party again waits for the rest of its
/// own log, once a device has sent all it had of the party. Then it goes on
/// from what came back: the rest never left this device, or is on a device
/// that is not here.
const PATIENCE: Duration = Duration::from_secs(2);

/// Waits until a moment, or for ever when there is none.
async fn until(moment: Option<Instant>) {
    match moment {
        Some(moment) => tokio::time::sleep_until(moment).await,
        None => std::future::pending().await,
    }
}

/// This device's own log in a party.
struct Own {
    /// Its last entry. Held across a write, so two actions cannot claim the
    /// same position.
    head: Option<End>,
    /// The end of the log this device deleted, until that log is back. The
    /// device writes nothing while it waits.
    awaited: Option<End>,
    /// The party was left: nothing more is written.
    closed: bool,
}

/// What a party's own tasks share: the one that takes entries in, and one
/// for each link.
pub(crate) struct Shared {
    pub(crate) topic: Topic,
    pub(crate) key: SigningKey,
    pub(crate) store: SqliteStore,
    /// The member who started the party, as the invite names them.
    owner: VerifyingKey,
    handle: SyncHandle<Operation, TopicLogSyncEvent>,
    address_book: AddressBook,
    state: Mutex<State>,
    own: tokio::sync::Mutex<Own>,
    /// Whether this device may write: `false` while it waits for its own
    /// log.
    back: watch::Sender<bool>,
    left: Arc<Left>,
    pub(crate) changed: watch::Sender<u64>,
    pub(crate) links: Links,
    /// Where a link hands over the entries it received.
    pub(crate) arrived: mpsc::Sender<Arrived>,
}

impl Shared {
    /// The party as this device sees it now.
    pub(crate) fn party(&self) -> Party {
        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        Party::fold(&self.owner, state.ops.values())
    }

    /// Says that a member's device has this party, if the network knows
    /// where that device is. Sync with it then starts on the network too,
    /// and the link can go. A device the network does not know is left
    /// alone: the address book takes no word about a stranger.
    pub(crate) async fn expect(&self, member: VerifyingKey) {
        if let Ok(Some(_)) = self.address_book.node_info(member).await {
            let _ = self
                .address_book
                .add_topic(member, sync_membership(self.topic))
                .await;
        }
    }

    /// What the network says about one sync session: an entry, or that the
    /// session with a member runs or is over. Returns `true` when the other
    /// device has sent all it had of the party.
    async fn network_said(
        &self,
        early: &OooBuffer<Topic, ()>,
        event: p2panda_sync::FromSync<TopicLogSyncEvent>,
    ) -> bool {
        match event.event {
            TopicLogSyncEvent::OperationReceived { operation, .. } => {
                self.links.on_network(event.session_id, event.remote);
                self.take_in(early, operation, None).await;
            }
            TopicLogSyncEvent::SessionFinished { .. } | TopicLogSyncEvent::Failed { .. } => {
                self.links.off_network(event.session_id);
            }
            TopicLogSyncEvent::SyncFinished { .. } => {
                self.links.on_network(event.session_id, event.remote);
                return true;
            }
            TopicLogSyncEvent::SessionStarted
            | TopicLogSyncEvent::SyncStarted { .. }
            | TopicLogSyncEvent::LiveModeStarted => {
                self.links.on_network(event.session_id, event.remote);
            }
        }
        false
    }

    /// Takes note of an entry of this device's own log that another device
    /// brought back. With the last one, the device writes again.
    async fn came_back(&self, entry: End) {
        let mut own = self.own.lock().await;
        if own.head.is_none_or(|(seq, _)| entry.0 > seq) {
            own.head = Some(entry);
        }
        if own.awaited.is_some_and(|(seq, _)| entry.0 >= seq) {
            self.writes_again(&mut own);
        }
    }

    /// Whether this device waits for more of its own log than came back,
    /// from a party that did come back.
    async fn short_of_its_log(&self) -> bool {
        if *self.back.borrow() {
            return false;
        }
        let empty = self
            .state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .ops
            .is_empty();
        !empty && self.own.lock().await.awaited.is_some()
    }

    /// Stops waiting for the rest of this device's own log: it goes on from
    /// what came back.
    async fn go_on(&self) {
        let mut own = self.own.lock().await;
        if own.awaited.is_some() {
            self.writes_again(&mut own);
        }
    }

    fn writes_again(&self, own: &mut Own) {
        own.awaited = None;
        self.left.drop_for(&self.topic);
        self.back.send_replace(true);
    }

    /// Checks an entry that arrived and stores it. The one way in, for an
    /// entry from the network (`link` is `None`) and for one from a link:
    /// both are checked the same, and afterwards nothing tells them apart.
    ///
    /// What was stored goes on to everyone else this device reaches: an
    /// entry from the network to the links, and one from a link to the
    /// network and to the other links.
    async fn take_in(
        &self,
        early: &OooBuffer<Topic, ()>,
        operation: Box<Operation>,
        link: Option<u64>,
    ) {
        // Too large to be an action: not stored, not passed on.
        if operation
            .body
            .as_ref()
            .is_some_and(|body| body.as_bytes().len() > wire::MAX_BODY)
        {
            return;
        }
        let arrived = ingest_operation(
            &self.store,
            Some(early),
            &operation,
            &self.topic,
            &self.topic,
            false,
        )
        .await;
        let entries = match arrived {
            Ok(IngestResult::Inserted) => vec![*operation],
            Ok(IngestResult::Ordered(entries)) => entries,
            // A repeat, or an entry still waiting for the one before it.
            Ok(_) => return,
            Err(error) => {
                // Not what its author signed. A device only sends what it
                // stored, and it stores nothing like this: the other end of
                // the link made it up, or the link changed the bytes.
                if let (Some(link), true) = (link, forged(&error)) {
                    self.links.order(link, Why::Broken);
                }
                return;
            }
        };
        {
            let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            for entry in &entries {
                state.take(entry);
            }
        }
        // An entry of this device's own log comes from another device only
        // when this one deleted it: see [`Node::forget`].
        let me = self.key.verifying_key();
        let mine = entries
            .iter()
            .filter(|entry| entry.header.verifying_key == me)
            .map(|entry| (entry.header.seq_num, entry.hash))
            .max_by_key(|(seq, _)| *seq);
        if let Some(mine) = mine {
            self.came_back(mine).await;
        }
        self.changed.send_modify(|version| *version += 1);

        self.links.push(&entries, link);
        if link.is_some() {
            for entry in entries {
                // As in `Fissa::act`: it is stored, so sync delivers it
                // later when this fails.
                let _ = self.handle.publish(entry);
            }
        }
    }
}

/// Whether an entry was refused for not being what its author signed, as
/// opposed to not fitting the log this device has.
///
/// A fork (two entries at one place in a log) is not a forgery: its author
/// signed both, and a device that holds the other one would refuse this one
/// from anyone.
fn forged(error: &IngestError) -> bool {
    match error {
        IngestError::HashMismatch => true,
        IngestError::InvalidOperation(error) => matches!(
            error,
            OperationError::MissingSignature
                | OperationError::SignatureMismatch
                | OperationError::PayloadMismatch
                | OperationError::MissingPayloadHash
                | OperationError::InconsistentPayloadInfo
        ),
        IngestError::StoreError(_) => false,
    }
}

/// The operations of one party, as far as this device has them.
#[derive(Default)]
struct State {
    ops: BTreeMap<Hash, Op>,
}

impl State {
    /// Reads a stored entry into the party. An entry whose body this version
    /// does not know stays in the store, and is passed on, but is not folded.
    fn take(&mut self, entry: &Operation) {
        let body = entry.body.as_ref().map(Body::as_bytes);
        self.read(&entry.header.encode(), body);
    }

    /// The same, from the bytes of a header. The signature is checked again:
    /// what is on disk is trusted no more than what came over the network.
    fn read(&mut self, header: &[u8], body: Option<&[u8]>) {
        if let Ok(op) = wire::read(header, body) {
            self.ops.insert(op.id, op);
        }
    }
}

/// One party on this device. Dropping it stops syncing the party, and ends
/// its links.
pub struct Fissa {
    shared: Arc<Shared>,
    /// The task that takes entries in. `None` once the party is closed.
    receiver: Mutex<Option<JoinHandle<()>>>,
}

impl Fissa {
    /// Does something in the party: signs it, stores it and sends it to the
    /// devices that are connected. The others get it when they next sync.
    ///
    /// # Errors
    ///
    /// When the entry cannot be written or stored, when this device still
    /// waits for its own earlier entries ([`Fissa::waits`]), and after
    /// [`Fissa::close`].
    pub async fn act(&self, action: Action) -> Result<Op, Error> {
        let shared = &self.shared;
        let mut own = shared.own.lock().await;
        if own.closed {
            return Err(Error::Left);
        }
        if own.awaited.is_some() {
            return Err(Error::NotBack);
        }
        let entry = wire::write(&shared.key, own.head, now(), action)
            .map_err(|error| Error::Write(error.to_string()))?;
        ingest_operation(
            &shared.store,
            None,
            &entry,
            &shared.topic,
            &shared.topic,
            false,
        )
        .await
        .map_err(|error| Error::Store(error.to_string()))?;
        own.head = Some((entry.header.seq_num, entry.hash));
        drop(own);

        let body = entry.body.as_ref().map(Body::as_bytes);
        let op = wire::read(&entry.header.encode(), body)
            .map_err(|error| Error::Write(error.to_string()))?;
        shared
            .state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .ops
            .insert(op.id, op.clone());
        shared.changed.send_modify(|version| *version += 1);

        // Reaches the devices connected right now, on the network and over
        // links. It is already stored, so a failure here costs nothing:
        // sync delivers it later.
        shared.links.push(std::slice::from_ref(&entry), None);
        let _ = shared.handle.publish(entry);
        Ok(op)
    }

    /// Whether this device writes nothing yet. It was in this party
    /// before and deleted what it held of it ([`Node::forget`]), and its
    /// own earlier entries are not back from the other devices.
    ///
    /// It writes again when they are, or two seconds after a device has
    /// sent all it had of the party: then it goes on from what came back.
    /// In a party that no device brings, it keeps waiting.
    #[must_use]
    pub fn waits(&self) -> bool {
        !*self.shared.back.borrow()
    }

    /// Becomes `true` when this device may write: see [`Fissa::waits`].
    #[must_use]
    pub fn back(&self) -> watch::Receiver<bool> {
        self.shared.back.subscribe()
    }

    /// Stops the party on this device: nothing more of it is stored or
    /// written, and its links end. When this returns, [`Node::forget`]
    /// deletes it for good, whoever else still holds this `Fissa`.
    pub async fn close(&self) {
        self.shared.own.lock().await.closed = true;
        let receiver = self
            .receiver
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if let Some(receiver) = receiver {
            receiver.abort();
            // Until the task is gone: an entry it was storing is in the
            // store or not, and no other follows.
            let _ = receiver.await;
        }
        self.shared.links.close_all();
    }

    /// The member this device is in the party.
    #[must_use]
    pub fn me(&self) -> VerifyingKey {
        self.shared.key.verifying_key()
    }

    /// The party as this device sees it now.
    #[must_use]
    pub fn party(&self) -> Party {
        self.shared.party()
    }

    /// Changes whenever the party may have changed. Wait on it instead of
    /// polling.
    #[must_use]
    pub fn changes(&self) -> watch::Receiver<u64> {
        self.shared.changed.subscribe()
    }

    /// Syncs the party with another device over a stream of bytes that
    /// something else carries: see [`crate::link`]. `side` says which of
    /// the two devices opened the connection.
    ///
    /// Must be called from within the runtime the party was joined on.
    #[must_use]
    pub fn link(&self, line: Line, side: Side) -> Link {
        Links::open(&self.shared, line, side)
    }

    /// The members at the other end of a link now.
    #[must_use]
    pub fn linked(&self) -> Vec<VerifyingKey> {
        self.shared.links.members()
    }

    /// Whether the network reaches a member now: a link to them is not
    /// needed.
    #[must_use]
    pub fn on_network(&self, member: &VerifyingKey) -> bool {
        self.shared.links.reached_for(member).is_some()
    }

    /// Says a small message to the devices at the other end of a link, who
    /// pass it on. Like [`Node::gossip`], it is not stored, and a device
    /// only hears what is said while it listens. `channel` keeps the kinds
    /// of message apart.
    pub fn say_on_links(&self, channel: u8, message: &[u8]) {
        self.shared.links.say(channel, message);
    }

    /// What the links say from now on: the channel and the message.
    #[must_use]
    pub fn heard_on_links(&self) -> broadcast::Receiver<(u8, Vec<u8>)> {
        self.shared.links.listen()
    }
}

#[cfg(test)]
impl Fissa {
    /// How many entries of a member this device has in its store.
    pub(crate) async fn stored_of(&self, member: &VerifyingKey) -> usize {
        let shared = &self.shared;
        let logs: BTreeMap<VerifyingKey, Vec<Topic>> =
            TopicStore::resolve(&shared.store, &shared.topic)
                .await
                .expect("the store answers");
        let mut count = 0;
        for log_id in logs.get(member).into_iter().flatten() {
            let mut entries = LogStore::<AnyOperation, _, Topic, _, _>::log_entries(
                &shared.store,
                member,
                log_id,
                None,
                None,
            )
            .expect("the store answers");
            while let Some(entry) = entries.next().await {
                entry.expect("the entry reads");
                count += 1;
            }
        }
        count
    }
}

impl Drop for Fissa {
    fn drop(&mut self) {
        let receiver = self
            .receiver
            .get_mut()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if let Some(receiver) = receiver {
            receiver.abort();
        }
        self.shared.links.close_all();
    }
}

/// The device's clock, in microseconds.
pub(crate) fn now() -> u64 {
    let since_epoch = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    u64::try_from(since_epoch.as_micros()).unwrap_or(u64::MAX)
}

/// What `p2panda-net` mixes a topic with to name the gossip overlay on which
/// log sync finds the devices to sync with. Copied from its 0.8.3 source
/// (`sync/actors/manager.rs`), where it is private. If an upgrade changes it,
/// [`Node::expect_in`] stops helping and the test of a found device joining
/// fails on its time limit.
const SYNC_MEMBERSHIP_MIX: [u8; 32] = [
    253, 6, 251, 217, 173, 228, 215, 244, 130, 181, 150, 142, 220, 244, 49, 219, 35, 94, 163, 197,
    229, 93, 143, 227, 97, 61, 38, 202, 63, 250, 26, 233,
];

/// The topic of the overlay on which the devices of a party find each other
/// for sync.
fn sync_membership(party: Topic) -> Topic {
    Hash::digest([party.as_bytes().as_slice(), SYNC_MEMBERSHIP_MIX.as_slice()].concat()).into()
}

#[cfg(test)]
pub(crate) mod tests;
