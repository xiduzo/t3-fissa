use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use fissa_core::{Action, HostAction, Party, TrackId, Vote};
use p2panda_core::{Header, SigningKey, Topic, VerifyingKey};
use p2panda_sync::protocols::{LogSyncMessage, TopicLogSyncMessage};
use tokio::sync::{broadcast, mpsc};
use tokio::task::JoinHandle;
use tokio::time::{sleep, timeout};

use super::frame::{
    self, frame, Frame, Hello, Parser, Synced, ACK, BYE, HELLO, MAX_PAYLOAD, PROOF, SYNC,
};
use super::*;
use crate::node::tests::{add, eventually, on_this_machine};
use crate::node::{now, Fissa, Node};

/// How long a test waits for something that should happen. Long, so that a
/// slow machine passes too.
const PATIENCE: Duration = Duration::from_secs(30);

/// A device, and where it is on the network. No other device in a test
/// knows that unless the test says so: what reaches a device then comes
/// over a link.
async fn device_at(links: Limits) -> (Node, SocketAddr) {
    let (mut config, address) = on_this_machine();
    config.links = links;
    let node = Node::start(SigningKey::generate(), config)
        .await
        .expect("the device starts");
    (node, address)
}

async fn device() -> Node {
    device_at(Limits::default()).await.0
}

/// A device that started a party, and the party on it.
async fn host(party: u8) -> (Node, Fissa, Topic) {
    host_with(party, Limits::default()).await
}

async fn host_with(party: u8, links: Limits) -> (Node, Fissa, Topic) {
    let (node, _) = device_at(links).await;
    let topic = Topic::from([party; 32]);
    let fissa = node.join(topic, node.id()).await.expect("the host joins");
    (node, fissa, topic)
}

/// A device that has the invite to a party and nothing of the party yet.
async fn guest(topic: Topic, owner: &Node) -> (Node, Fissa) {
    let node = device().await;
    let fissa = node.join(topic, owner.id()).await.expect("the guest joins");
    (node, fissa)
}

async fn adds(fissa: &Fissa, tracks: usize, named: &str) {
    for track in 0..tracks {
        fissa
            .act(add(&format!("{named} {track}")))
            .await
            .expect("the track is added");
    }
}

async fn removes(host: &Fissa, member: VerifyingKey) {
    let term = host.party().host.term;
    let does = HostAction::Remove { member };
    host.act(Action::Host { term, does })
        .await
        .expect("the host removes the member");
}

/// Waits until a device sees the party exactly as another one does.
async fn catches_up(behind: &Fissa, ahead: &Fissa, what: &str) -> Party {
    let whole = ahead.party();
    eventually(behind, what, |party| *party == whole).await
}

/// Waits until a device has stored this many entries of a member.
async fn stores(fissa: &Fissa, member: &Node, at_least: usize, what: &str) {
    let stored = async {
        while fissa.stored_of(&member.id()).await < at_least {
            sleep(Duration::from_millis(20)).await;
        }
    };
    timeout(PATIENCE, stored)
        .await
        .unwrap_or_else(|_| panic!("after 30 seconds, still not true: {what}"));
}

/// What happens to a piece of bytes on its way between two devices.
enum Carry {
    /// These bytes arrive in its place.
    On(Vec<u8>),
    /// Nothing arrives any more, and the connection stays open: the other
    /// device is out of reach and neither phone has noticed yet.
    Hold,
}

type Meddle = Box<dyn FnMut(Vec<u8>) -> Carry + Send>;

fn untouched() -> Meddle {
    Box::new(Carry::On)
}

/// Carries the bytes until the test says the device is out of reach. From
/// then on nothing comes through, and the connection is not closed.
fn until_out_of_reach(gone: &Arc<AtomicBool>) -> Meddle {
    let gone = Arc::clone(gone);
    Box::new(move |bytes| {
        if gone.load(Ordering::Relaxed) {
            Carry::Hold
        } else {
            Carry::On(bytes)
        }
    })
}

/// Changes the bytes frame by frame: `change` says what goes on in place of
/// each frame.
fn by_frame(mut change: impl FnMut(Frame) -> Vec<u8> + Send + 'static) -> Meddle {
    let mut parser = Parser::default();
    Box::new(move |bytes| {
        parser.take(&bytes);
        let mut on = Vec::new();
        while let Some(frame) = parser.next().expect("the device sends no frame too large") {
            on.extend_from_slice(&change(frame));
        }
        Carry::On(on)
    })
}

fn whole(frame: &Frame) -> Vec<u8> {
    self::frame(frame.kind, &frame.payload).expect("the frame was read, so it fits")
}

/// An entry as it travels: its header, and its body if it has one.
type Raw = (Vec<u8>, Option<Vec<u8>>);

/// The entry a frame carries, if it carries one.
fn entry(frame: &Frame) -> Option<Raw> {
    if frame.kind != SYNC {
        return None;
    }
    match frame::synced(&frame.payload)? {
        Synced::Message(message) => match *message {
            TopicLogSyncMessage::Sync(LogSyncMessage::Operation(entry))
            | TopicLogSyncMessage::Live(entry) => Some(entry),
            _ => None,
        },
        Synced::OtherSession => None,
    }
}

/// A frame that carries this entry in a sync.
fn carrying(entry: Raw) -> Vec<u8> {
    let message = TopicLogSyncMessage::<Topic>::Sync(LogSyncMessage::Operation(entry));
    frame(SYNC, &frame::sync(&message).expect("the entry encodes")).expect("the entry fits")
}

/// Puts other bytes in place of the first entry that passes, and changes
/// nothing else.
fn in_place_of_the_first_entry(mut change: impl FnMut(Raw) -> Vec<u8> + Send + 'static) -> Meddle {
    let mut changed = false;
    by_frame(move |frame| match entry(&frame) {
        Some(entry) if !changed => {
            changed = true;
            change(entry)
        }
        _ => whole(&frame),
    })
}

/// Writes down the kind of every frame that passes, and changes nothing.
fn noting(kinds: &Arc<Mutex<Vec<u8>>>) -> Meddle {
    let kinds = Arc::clone(kinds);
    by_frame(move |frame| {
        kinds
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(frame.kind);
        whole(&frame)
    })
}

/// What carries the bytes between two devices in a test, in place of two
/// radios.
struct Air {
    /// How many bytes went to the device that dialed.
    to_dialer: Arc<AtomicU64>,
    pumps: [JoinHandle<()>; 2],
}

impl Air {
    /// The connection drops.
    fn cut(&self) {
        for pump in &self.pumps {
            pump.abort();
        }
    }

    fn to_dialer(&self) -> u64 {
        self.to_dialer.load(Ordering::Relaxed)
    }
}

impl Drop for Air {
    fn drop(&mut self) {
        self.cut();
    }
}

/// How many bytes of a party reach a guest who then walks out of reach.
const REACHED: u64 = 24 * 1024;

/// How many bytes a radio hands over at a time. Small and odd, so that no
/// frame arrives in one piece.
const PIECE: usize = 97;

fn pump(
    mut from: mpsc::Receiver<Vec<u8>>,
    to: mpsc::Sender<Vec<u8>>,
    mut meddle: Meddle,
    carried: Arc<AtomicU64>,
) -> JoinHandle<()> {
    tokio::spawn(async move {
        while let Some(bytes) = from.recv().await {
            let bytes = match meddle(bytes) {
                Carry::On(bytes) => bytes,
                Carry::Hold => std::future::pending().await,
            };
            carried.fetch_add(bytes.len() as u64, Ordering::Relaxed);
            for piece in bytes.chunks(PIECE) {
                if to.send(piece.to_vec()).await.is_err() {
                    return;
                }
            }
        }
    })
}

/// Two devices with a link between them.
struct Linked {
    dialer: Link,
    answerer: Link,
    air: Air,
}

impl Linked {
    /// Waits until each side proved its key to the other.
    async fn up(&mut self, dialer: &Node, answerer: &Node) {
        let up = async { (self.dialer.linked().await, self.answerer.linked().await) };
        let up = timeout(PATIENCE, up).await.expect("the two say hello");
        assert_eq!(up, (Ok(answerer.id()), Ok(dialer.id())));
    }

    /// Waits until the link is over on both devices, and says how it ended
    /// on the one that dialed and on the one that answered.
    async fn over(&mut self) -> (Ended, Ended) {
        let ended = async { (self.dialer.ended().await, self.answerer.ended().await) };
        timeout(PATIENCE, ended)
            .await
            .expect("the link ends on both devices")
    }

    /// Whether the link is up on both devices.
    fn is_up(&self) -> bool {
        matches!(self.dialer.phase(), Phase::Linked(_))
            && matches!(self.answerer.phase(), Phase::Linked(_))
    }
}

/// Links two devices. Nothing else joins them.
fn link(dialer: &Fissa, answerer: &Fissa) -> Linked {
    link_through(dialer, answerer, untouched(), untouched())
}

/// The same, with something done to the bytes on their way to each device.
fn link_through(
    dialer: &Fissa,
    answerer: &Fissa,
    to_answerer: Meddle,
    to_dialer: Meddle,
) -> Linked {
    let (dialers_line, dialers_radio) = line();
    let (answerers_line, answerers_radio) = line();
    let (dialer_hears, dialer_says) = dialers_radio.split();
    let (answerer_hears, answerer_says) = answerers_radio.split();
    let carried = Arc::<AtomicU64>::default();
    let air = Air {
        to_dialer: Arc::clone(&carried),
        pumps: [
            pump(dialer_says, answerer_hears, to_answerer, Arc::default()),
            pump(answerer_says, dialer_hears, to_dialer, carried),
        ],
    };
    Linked {
        dialer: dialer.link(dialers_line, Side::Dialed),
        answerer: answerer.link(answerers_line, Side::Answered),
        air,
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_party_made_on_one_device_arrives_whole_on_the_other() {
    let (host_node, at_host, topic) = host(21).await;
    adds(&at_host, 200, "song").await;
    let (guest_node, at_guest) = guest(topic, &host_node).await;

    let mut linked = link(&at_guest, &at_host);
    linked.up(&guest_node, &host_node).await;

    let seen = catches_up(&at_guest, &at_host, "the guest has the whole party").await;
    assert_ne!(seen.queue.len(), 0);
    assert_eq!(at_guest.stored_of(&host_node.id()).await, 200);
    assert!(
        linked.air.to_dialer() > 2 * WINDOW,
        "the party is larger than a device sends before it is told to go on"
    );
    assert!(linked.is_up(), "the link stays for what comes next");
}

#[tokio::test(flavor = "multi_thread")]
async fn what_either_device_does_while_linked_reaches_the_other() {
    let (host_node, at_host, topic) = host(22).await;
    let (guest_node, at_guest) = guest(topic, &host_node).await;
    let mut linked = link(&at_guest, &at_host);
    linked.up(&guest_node, &host_node).await;

    at_host
        .act(add("first"))
        .await
        .expect("the host adds a track");
    eventually(&at_guest, "the guest sees the host's track", |party| {
        party.queue.len() == 1
    })
    .await;

    at_guest
        .act(Action::Vote {
            track: TrackId("first".to_owned()),
            round: 0,
            vote: Vote::Up,
        })
        .await
        .expect("the guest votes");
    eventually(&at_host, "the host sees the guest's vote", |party| {
        party.queue.first().is_some_and(|queued| queued.score == 1)
    })
    .await;

    let at_the_guest = catches_up(&at_guest, &at_host, "both see the same party").await;
    assert_eq!(at_the_guest.queue[0].added_by, host_node.id());
}

#[tokio::test(flavor = "multi_thread")]
async fn two_devices_that_were_apart_bring_each_other_up_to_date() {
    let (host_node, at_host, topic) = host(23).await;
    adds(&at_host, 3, "from the host").await;
    let (guest_node, at_guest) = guest(topic, &host_node).await;
    adds(&at_guest, 2, "from the guest").await;

    let mut linked = link(&at_host, &at_guest);
    linked.up(&host_node, &guest_node).await;

    let at_the_host = eventually(&at_host, "the host has the guest's tracks", |party| {
        party.queue.len() == 5
    })
    .await;
    let at_the_guest = eventually(&at_guest, "the guest has the host's tracks", |party| {
        party.queue.len() == 5
    })
    .await;
    assert_eq!(at_the_host, at_the_guest);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_removed_member_loses_the_link_and_gets_no_new_one() {
    let (host_node, at_host, topic) = host(24).await;
    let (troll_node, at_troll) = guest(topic, &host_node).await;
    let mut linked = link(&at_troll, &at_host);
    linked.up(&troll_node, &host_node).await;
    at_troll.act(add("noise")).await.expect("the troll adds");
    eventually(&at_host, "the host hears the troll", |party| {
        party.queue.len() == 1
    })
    .await;

    removes(&at_host, troll_node.id()).await;

    assert_eq!(
        linked.over().await,
        (Ended::theirs(Why::Removed), Ended::ours(Why::Removed))
    );

    // What the troll does from here on stays on the troll's own device, and
    // what the party does stays away from it.
    at_troll
        .act(add("more noise"))
        .await
        .expect("the troll adds");
    at_host.act(add("music")).await.expect("the host adds");
    let to_the_troll = Arc::default();
    let mut again = link_through(&at_troll, &at_host, untouched(), noting(&to_the_troll));

    assert_eq!(
        again.over().await,
        (Ended::theirs(Why::Removed), Ended::ours(Why::Removed))
    );
    let to_the_troll = to_the_troll
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    assert!(
        !to_the_troll.contains(&SYNC),
        "the host sent the troll something of the party: {to_the_troll:?}"
    );
    assert_eq!(to_the_troll.last(), Some(&BYE));
    assert_eq!(at_host.stored_of(&troll_node.id()).await, 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_device_of_another_party_is_refused() {
    let (_host_node, at_host, _) = host(25).await;
    let (_other_node, at_other, _) = host(26).await;
    adds(&at_other, 2, "from another party").await;

    let mut linked = link(&at_other, &at_host);

    // Each ends the link itself, or hears the other one end it first.
    let (at_the_other, at_the_host) = linked.over().await;
    assert_eq!(
        (at_the_other.why, at_the_host.why),
        (Why::OtherParty, Why::OtherParty)
    );
    assert_eq!(at_host.party().queue.len(), 0);
}

/// Something that speaks to a device over a link by hand: it has a key and
/// says what it likes.
struct Stranger {
    key: SigningKey,
    radio: Radio,
    parser: Parser,
}

impl Stranger {
    /// Opens a connection to a party on a device. Returns the link as the
    /// device sees it.
    fn dials(fissa: &Fissa) -> (Self, Link) {
        let (line, radio) = line();
        let stranger = Self {
            key: SigningKey::generate(),
            radio,
            parser: Parser::default(),
        };
        (stranger, fissa.link(line, Side::Answered))
    }

    async fn says(&self, kind: u8, payload: &[u8]) {
        let bytes = frame(kind, payload).expect("the payload fits");
        self.radio
            .heard(bytes)
            .await
            .expect("the device still listens");
    }

    /// The next frame the device sends, apart from how far it has read.
    /// `None` when the device ended the link.
    async fn hears(&mut self) -> Option<Frame> {
        loop {
            match self.parser.next().expect("no frame is too large") {
                Some(frame) if frame.kind == ACK => {}
                Some(frame) => return Some(frame),
                None => {
                    let bytes = timeout(PATIENCE, self.radio.next())
                        .await
                        .expect("the device says something or ends the link")?;
                    self.parser.take(&bytes);
                }
            }
        }
    }

    /// Everything the device says until it ends the link.
    async fn hears_out(&mut self) -> Vec<Frame> {
        let mut frames = Vec::new();
        while let Some(frame) = self.hears().await {
            frames.push(frame);
        }
        frames
    }

    /// The device's hello.
    async fn is_greeted(&mut self) -> Hello {
        let hello = self.hears().await.expect("the device says hello");
        assert_eq!(hello.kind, HELLO);
        Hello::read(&hello.payload).expect("the hello reads")
    }
}

/// The last frame of a link that a device ended for this reason.
fn bye(why: Why) -> Frame {
    Frame {
        kind: BYE,
        payload: vec![why.byte()],
    }
}

fn kinds(frames: &[Frame]) -> Vec<u8> {
    frames.iter().map(|frame| frame.kind).collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_device_that_cannot_prove_the_key_it_names_is_refused() {
    let (_host_node, at_host, topic) = host(27).await;
    adds(&at_host, 3, "song").await;
    let (mut stranger, mut link) = Stranger::dials(&at_host);

    // It names someone else's key, and signs with its own.
    let someone = SigningKey::generate().verifying_key();
    let mine = Hello::new(topic, someone, now());
    stranger.says(HELLO, &mine.bytes()).await;
    let theirs = stranger.is_greeted().await;
    let proof = frame::prove(&stranger.key, Side::Dialed, &mine, &theirs);
    stranger.says(PROOF, &proof).await;

    assert_eq!(link.linked().await, Err(Ended::ours(Why::Proof)));
    let said = stranger.hears_out().await;
    assert!(
        !kinds(&said).contains(&SYNC),
        "the device said something of the party"
    );
    assert_eq!(said.last(), Some(&bye(Why::Proof)));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_device_that_speaks_another_version_is_refused() {
    let (_host_node, at_host, topic) = host(28).await;
    let (mut stranger, mut link) = Stranger::dials(&at_host);

    // A later version, whose hello says more than this one reads.
    let mut hello = Hello::new(topic, stranger.key.verifying_key(), now());
    hello.version = 2;
    let mut bytes = hello.bytes();
    bytes.extend_from_slice(b"and more");
    stranger.says(HELLO, &bytes).await;

    assert_eq!(link.linked().await, Err(Ended::ours(Why::Version)));
    let said = stranger.hears_out().await;
    assert!(
        !kinds(&said).contains(&SYNC),
        "the device said something of the party"
    );
    assert_eq!(said.last(), Some(&bye(Why::Version)));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_device_that_does_not_say_hello_is_dropped_after_a_while() {
    let impatient = Limits {
        hello_within: Duration::from_millis(200),
        ..Limits::default()
    };
    let (_host_node, at_host, _) = host_with(29, impatient).await;
    let (mut stranger, mut link) = Stranger::dials(&at_host);

    let ended = timeout(PATIENCE, link.ended()).await.expect("it ends");

    assert_eq!(ended, Ended::ours(Why::Stalled));
    let said = stranger.hears_out().await;
    assert!(
        !kinds(&said).contains(&SYNC),
        "the device said something of the party"
    );
    assert_eq!(said.last(), Some(&bye(Why::Stalled)));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_frame_of_a_kind_a_newer_app_knows_is_skipped() {
    let (_host_node, at_host, topic) = host(30).await;
    let (mut stranger, mut link) = Stranger::dials(&at_host);
    let me = stranger.key.verifying_key();

    stranger.says(200, b"from the future").await;
    let mine = Hello::new(topic, me, now());
    stranger.says(HELLO, &mine.bytes()).await;
    let theirs = stranger.is_greeted().await;
    stranger.says(201, &[]).await;
    let proof = frame::prove(&stranger.key, Side::Dialed, &mine, &theirs);
    stranger.says(PROOF, &proof).await;

    assert_eq!(link.linked().await, Ok(me));
    let proof = stranger.hears().await.expect("the device proves its key");
    assert!(frame::proves(&proof.payload, Side::Dialed, &mine, &theirs));
}

/// A guest with three tracks of its own links to a host, and something is
/// put in place of the first entry on its way to the host. Returns how the
/// link ended on the guest and on the host, and how many of the guest's
/// entries the host stored.
async fn with_the_first_entry_replaced(
    party: u8,
    change: impl FnMut(Raw) -> Vec<u8> + Send + 'static,
) -> ((Ended, Ended), usize) {
    let (host_node, at_host, topic) = host(party).await;
    let (guest_node, at_guest) = guest(topic, &host_node).await;
    adds(&at_guest, 3, "from the guest").await;

    let mut linked = link_through(
        &at_guest,
        &at_host,
        in_place_of_the_first_entry(change),
        untouched(),
    );
    let ended = linked.over().await;

    (ended, at_host.stored_of(&guest_node.id()).await)
}

const BROKEN: (Ended, Ended) = (Ended::theirs(Why::Broken), Ended::ours(Why::Broken));

#[tokio::test(flavor = "multi_thread")]
async fn a_frame_over_the_limit_ends_the_link_and_nothing_of_it_is_stored() {
    let (ended, stored) = with_the_first_entry_replaced(31, |(header, body)| {
        let too_much = u32::try_from(MAX_PAYLOAD + 1).expect("it fits");
        let mut bytes = vec![SYNC];
        bytes.extend_from_slice(&too_much.to_be_bytes());
        bytes.extend_from_slice(&header);
        bytes.extend_from_slice(&body.unwrap_or_default());
        bytes
    })
    .await;

    assert_eq!(ended, BROKEN);
    assert_eq!(stored, 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_frame_that_does_not_read_ends_the_link_and_nothing_of_it_is_stored() {
    let (ended, stored) = with_the_first_entry_replaced(32, |_| {
        frame(SYNC, &[0, 0xff, 0xff, 0xff, 0xff]).expect("it fits")
    })
    .await;

    assert_eq!(ended, BROKEN);
    assert_eq!(stored, 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_entry_whose_body_was_changed_on_the_way_ends_the_link_and_is_not_stored() {
    let (ended, stored) = with_the_first_entry_replaced(33, |(header, body)| {
        let mut body = body.expect("an action has a body");
        *body.last_mut().expect("the body is not empty") ^= 1;
        carrying((header, Some(body)))
    })
    .await;

    assert_eq!(ended, BROKEN);
    assert_eq!(stored, 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_entry_its_author_did_not_sign_ends_the_link_and_is_not_stored() {
    let (ended, stored) = with_the_first_entry_replaced(34, |(header, body)| {
        let mut header = Header::<()>::decode(&header).expect("the header reads");
        header.signature = SigningKey::generate().sign(b"not this entry");
        carrying((header.encode(), body))
    })
    .await;

    assert_eq!(ended, BROKEN);
    assert_eq!(stored, 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_device_sends_no_further_ahead_than_the_other_said_it_took_in() {
    // Long enough that a slow machine is not taken for a stall.
    let impatient = Limits {
        stalled_after: Duration::from_secs(2),
        ..Limits::default()
    };
    let (host_node, at_host, topic) = host_with(35, impatient).await;
    adds(&at_host, 200, "song").await;
    let (_guest_node, at_guest) = guest(topic, &host_node).await;

    // The guest's word of how far it has read never reaches the host.
    let never_told = by_frame(|frame| match frame.kind {
        ACK => Vec::new(),
        _ => whole(&frame),
    });
    let sent = Arc::new(AtomicU64::new(0));
    let counted = by_frame({
        let sent = Arc::clone(&sent);
        move |frame| {
            if frame.kind != ACK && frame.kind != BYE {
                sent.fetch_add(frame.size(), Ordering::Relaxed);
            }
            whole(&frame)
        }
    });
    let mut linked = link_through(&at_guest, &at_host, never_told, counted);

    assert_eq!(
        linked.over().await,
        (Ended::theirs(Why::Stalled), Ended::ours(Why::Stalled))
    );
    let sent = sent.load(Ordering::Relaxed);
    assert!(sent <= WINDOW, "the host sent {sent} bytes unasked");
    assert!(sent > WINDOW / 2, "the host sent only {sent} bytes");
    assert!(at_guest.stored_of(&host_node.id()).await < 200);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_link_that_drops_in_the_middle_of_a_sync_keeps_what_arrived_and_the_next_brings_the_rest()
{
    let (host_node, at_host, topic) = host(36).await;
    adds(&at_host, 200, "song").await;
    let (guest_node, at_guest) = guest(topic, &host_node).await;

    // The guest walks out of reach when a part of the party has come over.
    let mut carried = 0;
    let out_of_reach = Box::new(move |bytes: Vec<u8>| {
        carried += bytes.len() as u64;
        if carried > REACHED {
            Carry::Hold
        } else {
            Carry::On(bytes)
        }
    });
    let mut linked = link_through(&at_guest, &at_host, untouched(), out_of_reach);
    stores(
        &at_guest,
        &host_node,
        10,
        "the guest has a part of the party",
    )
    .await;
    linked.air.cut();

    assert_eq!(
        linked.over().await,
        (Ended::theirs(Why::Closed), Ended::theirs(Why::Closed))
    );
    let kept = at_guest.stored_of(&host_node.id()).await;
    assert!((10..200).contains(&kept), "the guest kept {kept} entries");

    let mut again = link(&at_guest, &at_host);
    again.up(&guest_node, &host_node).await;
    catches_up(&at_guest, &at_host, "the guest has the whole party").await;
    assert_eq!(at_guest.stored_of(&host_node.id()).await, 200);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_device_that_lets_the_party_go_ends_its_links() {
    let (host_node, at_host, topic) = host(37).await;
    let (guest_node, at_guest) = guest(topic, &host_node).await;
    let mut linked = link(&at_guest, &at_host);
    linked.up(&guest_node, &host_node).await;

    drop(at_guest);

    assert_eq!(
        linked.over().await,
        (Ended::ours(Why::Closed), Ended::theirs(Why::Closed))
    );
    assert_eq!(at_host.linked().len(), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn what_a_link_brings_goes_on_to_the_network_and_what_the_network_brings_goes_on_to_the_link()
{
    // Three devices in a row. The first reaches the middle one only over a
    // link, and the last reaches it only over the network.
    let (far_node, at_far, topic) = host(41).await;
    adds(&at_far, 3, "from the far end").await;
    let (middle_node, middle_address) = device_at(Limits::default()).await;
    let near_node = device().await;
    near_node
        .know(middle_node.id(), [middle_address])
        .await
        .expect("the address is taken");
    let owner = far_node.id();
    let at_middle = middle_node.join(topic, owner).await.expect("it joins");
    let at_near = near_node.join(topic, owner).await.expect("it joins");
    let mut linked = link(&at_middle, &at_far);
    linked.up(&middle_node, &far_node).await;

    eventually(&at_near, "the network has what the link brought", |party| {
        party.queue.len() == 3
    })
    .await;

    at_near
        .act(add("from the near end"))
        .await
        .expect("the near one adds");
    eventually(&at_far, "the link has what the network brought", |party| {
        party.queue.len() == 4
    })
    .await;

    // And so does what is done while all three are connected.
    at_far.act(add("late")).await.expect("the far one adds");
    let at_the_near = eventually(&at_near, "the near one has the late track", |party| {
        party.queue.len() == 5
    })
    .await;
    let at_the_middle = catches_up(&at_middle, &at_far, "the middle one has it all").await;
    assert_eq!(at_the_near, at_the_middle);
    assert_eq!(at_the_near, at_far.party());
    assert!(linked.is_up());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_device_between_two_links_passes_on_what_each_brings() {
    let (far_node, at_far, topic) = host(42).await;
    adds(&at_far, 2, "from the far end").await;
    let (middle_node, at_middle) = guest(topic, &far_node).await;
    let (near_node, at_near) = guest(topic, &far_node).await;
    let mut one = link(&at_middle, &at_far);
    let mut other = link(&at_near, &at_middle);
    one.up(&middle_node, &far_node).await;
    other.up(&near_node, &middle_node).await;

    eventually(&at_near, "the near one has the far one's tracks", |party| {
        party.queue.len() == 2
    })
    .await;

    at_near
        .act(add("from the near end"))
        .await
        .expect("the near one adds");
    let at_the_far = eventually(&at_far, "the far one has the near one's track", |party| {
        party.queue.len() == 3
    })
    .await;
    let at_the_middle = catches_up(&at_middle, &at_far, "the middle one has it all").await;
    let at_the_near = catches_up(&at_near, &at_far, "the near one has it all").await;
    assert_eq!(at_the_far, at_the_middle);
    assert_eq!(at_the_far, at_the_near);
}

#[tokio::test(flavor = "multi_thread")]
async fn of_two_links_that_two_devices_opened_to_each_other_the_one_the_lower_key_opened_stays() {
    let (host_node, at_host, topic) = host(43).await;
    let (guest_node, at_guest) = guest(topic, &host_node).await;

    let by_the_guest = link(&at_guest, &at_host);
    let by_the_host = link(&at_host, &at_guest);
    let (mut stays, mut goes) = if guest_node.id() < host_node.id() {
        (by_the_guest, by_the_host)
    } else {
        (by_the_host, by_the_guest)
    };

    let (at_its_dialer, at_its_answerer) = goes.over().await;
    assert_eq!(
        (at_its_dialer.why, at_its_answerer.why),
        (Why::Duplicate, Why::Duplicate)
    );
    let stayed = timeout(PATIENCE, stays.dialer.linked())
        .await
        .expect("the other link comes up");
    assert!(stayed.is_ok(), "the other link ended too: {stayed:?}");

    // The link that stays carries the party.
    at_host.act(add("song")).await.expect("the host adds");
    eventually(&at_guest, "the guest sees the host's track", |party| {
        party.queue.len() == 1
    })
    .await;
    assert!(stays.is_up());
    assert_eq!(at_host.linked(), [guest_node.id()]);
    assert_eq!(at_guest.linked(), [host_node.id()]);
}

#[tokio::test(flavor = "multi_thread")]
async fn of_two_links_one_device_opened_at_once_both_devices_keep_the_same_one() {
    let (host_node, at_host, topic) = host(44).await;
    let (guest_node, at_guest) = guest(topic, &host_node).await;

    let mut one = link(&at_guest, &at_host);
    let mut other = link(&at_guest, &at_host);
    let (ended, stays) = timeout(PATIENCE, async {
        tokio::select! {
            ended = one.over() => (ended, &other),
            ended = other.over() => (ended, &one),
        }
    })
    .await
    .expect("one of the two ends");

    assert_eq!((ended.0.why, ended.1.why), (Why::Duplicate, Why::Duplicate));
    at_host.act(add("song")).await.expect("the host adds");
    eventually(&at_guest, "the guest sees the host's track", |party| {
        party.queue.len() == 1
    })
    .await;
    assert!(stays.is_up(), "the two devices each kept another link");
    assert_eq!(at_host.linked(), [guest_node.id()]);
    assert_eq!(at_guest.linked(), [host_node.id()]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_device_that_opens_a_link_again_keeps_the_new_one() {
    let (host_node, at_host, topic) = host(50).await;
    let (guest_node, at_guest) = guest(topic, &host_node).await;
    let gone = Arc::default();
    let mut lost = link_through(
        &at_guest,
        &at_host,
        until_out_of_reach(&gone),
        until_out_of_reach(&gone),
    );
    lost.up(&guest_node, &host_node).await;
    // The guest lost the host and the host has not noticed.
    gone.store(true, Ordering::Relaxed);

    let mut again = link(&at_guest, &at_host);
    again.up(&guest_node, &host_node).await;

    let ended = timeout(PATIENCE, lost.answerer.ended())
        .await
        .expect("the host ends the link it lost");
    assert_eq!(ended, Ended::ours(Why::Duplicate));
    at_host.act(add("song")).await.expect("the host adds");
    eventually(&at_guest, "the guest sees the host's track", |party| {
        party.queue.len() == 1
    })
    .await;
    assert!(again.is_up());
    drop(lost);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_device_keeps_no_more_links_than_its_limit() {
    let one_link = Limits {
        most: 1,
        ..Limits::default()
    };
    let (host_node, at_host, topic) = host_with(45, one_link).await;
    let (first_node, at_first) = guest(topic, &host_node).await;
    let (_second_node, at_second) = guest(topic, &host_node).await;
    let mut kept = link(&at_first, &at_host);
    kept.up(&first_node, &host_node).await;

    let mut refused = link(&at_second, &at_host);

    assert_eq!(
        refused.over().await,
        (Ended::theirs(Why::Full), Ended::ours(Why::Full))
    );
    at_host.act(add("song")).await.expect("the host adds");
    eventually(&at_first, "the first guest still hears the host", |party| {
        party.queue.len() == 1
    })
    .await;
    assert!(kept.is_up());
    assert_eq!(at_second.party().queue.len(), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_link_stays_when_the_network_reaches_the_same_member() {
    let (host_node, host_address) = device_at(Limits::default()).await;
    let (guest_node, _) = device_at(Limits::default()).await;
    let topic = Topic::from([46; 32]);
    let owner = host_node.id();
    let at_host = host_node.join(topic, owner).await.expect("it joins");
    let at_guest = guest_node.join(topic, owner).await.expect("it joins");
    guest_node
        .know(host_node.id(), [host_address])
        .await
        .expect("the address is taken");
    guest_node
        .expect_in(host_node.id(), topic)
        .await
        .expect("the host has the party");
    at_host.act(add("by network")).await.expect("the host adds");
    eventually(&at_guest, "the network brings the party", |party| {
        party.queue.len() == 1
    })
    .await;

    let mut linked = link(&at_guest, &at_host);
    linked.up(&guest_node, &host_node).await;
    at_host.act(add("by both")).await.expect("the host adds");

    let seen = catches_up(&at_guest, &at_host, "an entry that comes twice counts once").await;
    assert_eq!(seen.queue.len(), 2);
    assert!(linked.is_up(), "a locked phone is woken over the link");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_link_with_nothing_to_say_still_speaks_in_both_directions() {
    let often = Limits {
        speaks_every: Duration::from_millis(20),
        ..Limits::default()
    };
    let (host_node, at_host, topic) = host_with(48, often).await;
    let (guest_node, _) = device_at(often).await;
    let at_guest = guest_node
        .join(topic, host_node.id())
        .await
        .expect("it joins");
    let (to_host, to_guest) = (Arc::default(), Arc::default());

    let mut linked = link_through(&at_guest, &at_host, noting(&to_host), noting(&to_guest));
    linked.up(&guest_node, &host_node).await;

    let spoke = |kinds: &Arc<Mutex<Vec<u8>>>| {
        let kinds = kinds.lock().unwrap_or_else(PoisonError::into_inner);
        let signs = kinds.iter().filter(|kind| **kind == frame::HERE);
        signs.take(5).count() == 5
    };
    let spoken = async {
        while !spoke(&to_host) || !spoke(&to_guest) {
            sleep(Duration::from_millis(5)).await;
        }
    };
    timeout(PATIENCE, spoken).await.expect("both sides speak");
    assert!(linked.is_up());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_device_that_falls_further_behind_than_is_kept_for_it_loses_the_link() {
    let little = Limits {
        behind: 4,
        ..Limits::default()
    };
    let (host_node, at_host, topic) = host_with(47, little).await;
    at_host.act(add("first")).await.expect("the host adds");
    let (guest_node, at_guest) = guest(topic, &host_node).await;

    // The guest walks out of reach once it has the party so far.
    let gone = Arc::default();
    let mut linked = link_through(&at_guest, &at_host, untouched(), until_out_of_reach(&gone));
    linked.up(&guest_node, &host_node).await;
    catches_up(&at_guest, &at_host, "the guest has the first track").await;
    gone.store(true, Ordering::Relaxed);

    adds(&at_host, 300, "song").await;

    let ended = timeout(PATIENCE, linked.answerer.ended())
        .await
        .expect("the host ends the link");
    assert_eq!(ended, Ended::ours(Why::Slow));

    // The next link starts from what the guest has.
    let mut again = link(&at_guest, &at_host);
    again.up(&guest_node, &host_node).await;
    catches_up(&at_guest, &at_host, "the guest has the whole party").await;
}

async fn next(heard: &mut broadcast::Receiver<(u8, Vec<u8>)>) -> (u8, Vec<u8>) {
    timeout(PATIENCE, heard.recv())
        .await
        .expect("something is said")
        .expect("the listener kept up")
}

#[tokio::test(flavor = "multi_thread")]
async fn a_small_message_said_on_a_link_is_passed_on_and_heard_once() {
    // Three devices, each with a link to both others: a message reaches a
    // device by two ways.
    let (ann_node, at_ann, topic) = host(48).await;
    let (bo_node, at_bo) = guest(topic, &ann_node).await;
    let (cy_node, at_cy) = guest(topic, &ann_node).await;
    let mut links = [
        (link(&at_bo, &at_ann), &bo_node, &ann_node),
        (link(&at_cy, &at_bo), &cy_node, &bo_node),
        (link(&at_ann, &at_cy), &ann_node, &cy_node),
    ];
    for (linked, dialer, answerer) in &mut links {
        linked.up(dialer, answerer).await;
    }
    let mut ann_hears = at_ann.heard_on_links();
    let mut bo_hears = at_bo.heard_on_links();
    let mut cy_hears = at_cy.heard_on_links();

    at_ann.say_on_links(7, b"who is signed in?");
    assert_eq!(
        next(&mut bo_hears).await,
        (7, b"who is signed in?".to_vec())
    );
    assert_eq!(
        next(&mut cy_hears).await,
        (7, b"who is signed in?".to_vec())
    );

    // Each heard it once: the next thing they hear is the next thing said.
    at_cy.say_on_links(7, b"I am");
    assert_eq!(next(&mut bo_hears).await, (7, b"I am".to_vec()));
    assert_eq!(next(&mut ann_hears).await, (7, b"I am".to_vec()));

    at_bo.say_on_links(8, b"last");
    assert_eq!(next(&mut cy_hears).await, (8, b"last".to_vec()));
    assert_eq!(next(&mut ann_hears).await, (8, b"last".to_vec()));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_small_message_goes_no_further_than_a_few_devices() {
    // Six devices in a row.
    let (first_node, at_first, topic) = host(49).await;
    let mut row = vec![(first_node, at_first)];
    let mut links = Vec::new();
    for _ in 1..6 {
        let (node, fissa) = guest(topic, &row[0].0).await;
        let (before_node, before) = row.last().expect("the row has a device");
        let mut linked = link(&fissa, before);
        linked.up(&node, before_node).await;
        links.push(linked);
        row.push((node, fissa));
    }
    let mut hear: Vec<_> = row
        .iter()
        .map(|(_, fissa)| fissa.heard_on_links())
        .collect();

    // The fifth device is four links from the first, and that is as far as
    // a message goes. What the sixth hears next is its neighbour.
    row[0].1.say_on_links(1, b"far");
    assert_eq!(next(&mut hear[4]).await, (1, b"far".to_vec()));
    row[4].1.say_on_links(1, b"near");
    assert_eq!(next(&mut hear[5]).await, (1, b"near".to_vec()));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_device_that_deleted_a_party_and_has_only_a_link_goes_on_with_its_log() {
    let (host_node, at_host, topic) = host(51).await;
    adds(&at_host, 1, "of the host").await;
    let (guest_node, at_guest) = guest(topic, &host_node).await;
    let mut linked = link(&at_guest, &at_host);
    linked.up(&guest_node, &host_node).await;
    adds(&at_guest, 2, "reached the host").await;
    stores(
        &at_host,
        &guest_node,
        2,
        "the host has what the guest added",
    )
    .await;
    // The guest walks out of reach, adds one more track, and leaves.
    linked.air.cut();
    linked.over().await;
    adds(&at_guest, 1, "stayed with the guest").await;
    at_guest.close().await;
    drop(at_guest);
    guest_node
        .forget(topic)
        .await
        .expect("the party is deleted");

    let again = guest_node
        .join(topic, host_node.id())
        .await
        .expect("the guest joins again");
    assert!(again.waits());
    let mut linked = link(&again, &at_host);
    linked.up(&guest_node, &host_node).await;

    // Its last entry is on no device. The link says when the host has sent
    // all it had, and a little later the guest goes on from what came back.
    let mut back = again.back();
    timeout(PATIENCE, back.wait_for(|back| *back))
        .await
        .expect("the guest writes again")
        .expect("the party is open");
    assert_eq!(again.stored_of(&guest_node.id()).await, 2);
    let next = again.act(add("new")).await.expect("the track is added");
    assert_eq!(next.seq, 2, "in the place of the entry that is lost");
    catches_up(&at_host, &again, "the host takes the new entry").await;
    assert_eq!(at_host.stored_of(&guest_node.id()).await, 3, "no fork");
}
