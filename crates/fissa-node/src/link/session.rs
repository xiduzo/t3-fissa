//! One link from its first byte to its last: reading and writing frames,
//! the hello, and the sync that runs after it.

use std::convert::Infallible;
use std::sync::Arc;
use std::time::Duration;

use futures_util::StreamExt;
use p2panda_core::{Topic, VerifyingKey};
use p2panda_store::SqliteStore;
use p2panda_sync::protocols::{TopicLogSync, TopicLogSyncEvent, TopicLogSyncMessage};
use p2panda_sync::traits::Protocol;
use tokio::sync::{mpsc, watch};
use tokio::time::{sleep, sleep_until, timeout, Instant};

use super::frame::{
    self, frame, Frame, Hello, Parser, Synced, ACK, BYE, GOSSIP, HELLO, HERE, PROOF, SYNC, VERSION,
};
use super::links::Rank;
use super::{Arrived, Ended, Line, Phase, Side, Why, ACK_EVERY, WINDOW};
use crate::node::{now, Shared};

/// How many frames wait between the parts of a link before the part that
/// makes them has to wait.
const FRAMES: usize = 16;

/// How many things the sync has to report wait before it has to.
const EVENTS: usize = 64;

/// How long a link waits after a look at whether it should still be there.
const LOOK_AFTER: Duration = Duration::from_millis(200);

/// How far each side has come, shared by the part that reads and the part
/// that writes.
struct Flow {
    /// How many bytes of this side's frames the other side took in.
    acked: watch::Sender<u64>,
    /// How many bytes of the other side's frames this side took in, when
    /// that is due to be said.
    due: watch::Sender<u64>,
}

/// Runs a link until it ends, and says how it ended.
pub(super) async fn run(
    home: &Arc<Shared>,
    id: u64,
    line: Line,
    side: Side,
    mut ordered: mpsc::Receiver<Why>,
    phase: &watch::Sender<Phase>,
) -> Ended {
    let Line { heard, said } = line;
    let limits = home.links.limits;
    let flow = Flow {
        acked: watch::channel(0).0,
        due: watch::channel(0).0,
    };
    let (taken, frames) = mpsc::channel(FRAMES);
    let (out, leaving) = mpsc::channel(FRAMES);

    let ended = tokio::select! {
        ended = read(heard, taken, &flow) => ended,
        ended = write(leaving, &said, &flow, limits.stalled_after) => ended,
        ended = talk(home, id, side, frames, out, phase) => ended,
        Some(why) = ordered.recv() => Ended::ours(why),
    };

    // The last word, past everything that waits: why this side goes. When
    // the radio takes nothing any more it goes without.
    if ended.ours && ended.why != Why::Closed {
        if let Some(bye) = frame(BYE, &[ended.why.byte()]) {
            let _ = said.try_send(bye);
        }
    }
    ended
}

/// Cuts what the radio hands over into frames and passes them on. Says how
/// far it came when enough was read, and when it has read all there is.
///
/// When the radio closes the connection this does not end the link itself:
/// it lets go of its end, and the link ends when the frames that came
/// before are read. The other side's last word is among them.
async fn read(
    mut heard: mpsc::Receiver<Vec<u8>>,
    taken: mpsc::Sender<Frame>,
    flow: &Flow,
) -> Ended {
    let mut parser = Parser::default();
    let (mut read, mut told) = (0_u64, 0_u64);
    loop {
        let Some(bytes) = heard.recv().await else {
            drop(taken);
            return std::future::pending().await;
        };
        parser.take(&bytes);
        loop {
            let frame = match parser.next() {
                Ok(Some(frame)) => frame,
                Ok(None) => break,
                Err(_) => return Ended::ours(Why::Broken),
            };
            if frame.kind == ACK {
                let Some(acked) = frame::acked(&frame.payload) else {
                    return Ended::ours(Why::Broken);
                };
                flow.acked.send_if_modified(|so_far| {
                    let further = acked > *so_far;
                    if further {
                        *so_far = acked;
                    }
                    further
                });
                continue;
            }
            let size = frame.size();
            // Waits while the rest of the link is behind. Then nothing is
            // read, nothing is acknowledged, and the other side stops.
            if taken.send(frame).await.is_err() {
                return Ended::theirs(Why::Closed);
            }
            read += size;
            if read - told >= ACK_EVERY {
                told = read;
                flow.due.send_replace(read);
            }
        }
        if read > told && heard.is_empty() {
            told = read;
            flow.due.send_replace(read);
        }
    }
}

/// Hands the radio a piece of bytes, and gives up when it takes none for
/// too long.
///
/// A radio that is gone takes none either. The part that reads sees that
/// too, and ends the link after it read what came before. This part only
/// ends it when that does not happen.
async fn give(
    said: &mpsc::Sender<Vec<u8>>,
    bytes: Vec<u8>,
    patience: Duration,
) -> Result<(), Ended> {
    loop {
        let from = Instant::now();
        match timeout(patience, said.reserve()).await {
            Ok(Ok(room)) => {
                room.send(bytes);
                return Ok(());
            }
            Ok(Err(_)) => {
                sleep(patience).await;
                return Err(Ended::theirs(Why::Closed));
            }
            Err(_) if overslept(from + patience) => {}
            Err(_) => return Err(Ended::ours(Why::Stalled)),
        }
    }
}

/// Whether this device woke well after the moment it wanted to wake at. The
/// system stopped the app in between, and the radio with it. The time that
/// passed says nothing about the other side, so it is given anew.
fn overslept(wanted: Instant) -> bool {
    wanted.elapsed() > Duration::from_secs(2)
}

/// Sends frames, no further ahead of what the other side took in than the
/// window allows. What this side took in is said first and past the
/// window: it is what lets the other side go on.
///
/// A frame that waits for the window is not a stall while the other side
/// still takes bytes in, however slowly. It is one when nothing was taken
/// in for as long as the link is patient.
async fn write(
    mut leaving: mpsc::Receiver<Vec<u8>>,
    said: &mpsc::Sender<Vec<u8>>,
    flow: &Flow,
    patience: Duration,
) -> Ended {
    let mut acked = flow.acked.subscribe();
    let mut due = flow.due.subscribe();
    let (mut sent, mut told, mut taken_in) = (0_u64, 0_u64, 0_u64);
    let mut waiting: Option<Vec<u8>> = None;
    let mut moved = Instant::now();
    loop {
        let read = *due.borrow_and_update();
        if read > told {
            told = read;
            let Some(ack) = frame(ACK, &frame::ack(read)) else {
                return Ended::ours(Why::Broken);
            };
            if let Err(ended) = give(said, ack, patience).await {
                return ended;
            }
            continue;
        }
        let so_far = *acked.borrow_and_update();
        if so_far > taken_in {
            taken_in = so_far;
            moved = Instant::now();
        }
        if let Some(bytes) = waiting.take() {
            let ahead = sent.saturating_sub(taken_in);
            // A frame larger than the window goes when nothing is on the
            // way.
            if ahead == 0 || ahead + bytes.len() as u64 <= WINDOW {
                sent += bytes.len() as u64;
                if let Err(ended) = give(said, bytes, patience).await {
                    return ended;
                }
                moved = Instant::now();
                continue;
            }
            waiting = Some(bytes);
        }
        tokio::select! {
            changed = due.changed() => if changed.is_err() {
                return Ended::theirs(Why::Closed);
            },
            changed = acked.changed(), if waiting.is_some() => if changed.is_err() {
                return Ended::theirs(Why::Closed);
            },
            next = leaving.recv(), if waiting.is_none() => match next {
                Some(bytes) => {
                    waiting = Some(bytes);
                    moved = Instant::now();
                }
                None => return Ended::theirs(Why::Closed),
            },
            () = sleep_until(moved + patience), if waiting.is_some() => {
                if !overslept(moved + patience) {
                    return Ended::ours(Why::Stalled);
                }
                moved = Instant::now();
            }
        }
    }
}

/// Puts a frame in line to be sent. Waits while the line is full.
async fn send(out: &mpsc::Sender<Vec<u8>>, kind: u8, payload: &[u8]) -> Result<(), Ended> {
    let bytes = frame(kind, payload).ok_or(Ended::ours(Why::Broken))?;
    out.send(bytes)
        .await
        .map_err(|_| Ended::theirs(Why::Closed))
}

/// What the other side said in its last frame.
fn told(payload: &[u8]) -> Ended {
    Ended::theirs(
        payload
            .first()
            .map_or(Why::Other, |why| Why::from_byte(*why)),
    )
}

/// The next frame of the hello. Anything else that this version knows ends
/// the link: nothing is synced with a device that did not prove its key.
async fn greeting(frames: &mut mpsc::Receiver<Frame>, kind: u8) -> Result<Vec<u8>, Ended> {
    loop {
        let Some(frame) = frames.recv().await else {
            return Err(Ended::theirs(Why::Closed));
        };
        match frame.kind {
            got if got == kind => return Ok(frame.payload),
            BYE => return Err(told(&frame.payload)),
            HELLO | PROOF | SYNC | GOSSIP => return Err(Ended::ours(Why::Broken)),
            // A kind of frame a newer app knows.
            _ => {}
        }
    }
}

/// Says hello and hears it: both sides name their version, party and key,
/// and prove the key. Returns the member at the other end, and where the
/// link stands among the links between the two devices.
async fn shake(
    home: &Shared,
    side: Side,
    frames: &mut mpsc::Receiver<Frame>,
    out: &mpsc::Sender<Vec<u8>>,
) -> Result<(VerifyingKey, Rank), Ended> {
    let me = home.key.verifying_key();
    let mine = Hello::new(home.topic, me, now());
    send(out, HELLO, &mine.bytes()).await?;

    let said = greeting(frames, HELLO).await?;
    // The version is the first byte, whatever else a newer hello holds.
    if said.first().is_some_and(|version| *version != VERSION) {
        return Err(Ended::ours(Why::Version));
    }
    let theirs = Hello::read(&said).ok_or(Ended::ours(Why::Broken))?;
    if theirs.party != mine.party {
        return Err(Ended::ours(Why::OtherParty));
    }
    // A device has no link to itself, whoever says its hello back to it.
    if theirs.member == me {
        return Err(Ended::ours(Why::Proof));
    }
    send(out, PROOF, &frame::prove(&home.key, side, &mine, &theirs)).await?;

    let proof = greeting(frames, PROOF).await?;
    if !frame::proves(&proof, side, &mine, &theirs) {
        return Err(Ended::ours(Why::Proof));
    }
    let rank = match side {
        Side::Dialed => (me, mine.nonce),
        Side::Answered => (theirs.member, theirs.nonce),
    };
    Ok((theirs.member, rank))
}

/// What a link says and hears: the hello, then sync until the link ends.
async fn talk(
    home: &Arc<Shared>,
    id: u64,
    side: Side,
    mut frames: mpsc::Receiver<Frame>,
    out: mpsc::Sender<Vec<u8>>,
    phase: &watch::Sender<Phase>,
) -> Ended {
    let limits = home.links.limits;
    let shaken = timeout(limits.hello_within, shake(home, side, &mut frames, &out)).await;
    let (them, rank) = match shaken {
        Ok(Ok(shaken)) => shaken,
        Ok(Err(ended)) => return ended,
        Err(_) => return Ended::ours(Why::Stalled),
    };

    // A removed member's device gets nothing and gives nothing: what they
    // write is not heard anyway.
    if home.party().removed(&them) {
        return Ended::ours(Why::Removed);
    }
    let (live, live_rx) = mpsc::channel(limits.behind.max(1));
    if let Err(why) = home.links.admit(id, them, rank, live, out.clone()) {
        return Ended::ours(why);
    }
    phase.send_replace(Phase::Linked(them));
    // If the network knows where this member is, sync starts there now.
    home.expect(them).await;

    let (events_tx, mut events) = mpsc::channel(EVENTS);
    let (heard, mut hearing) = mpsc::channel::<TopicLogSyncMessage<Topic>>(FRAMES);
    let sync = TopicLogSync::<Topic, SqliteStore, Topic, ()>::new(
        home.topic,
        home.store.clone(),
        Some(live_rx),
        events_tx,
    );
    let mut sink = Box::pin(futures_util::sink::unfold(
        out.clone(),
        |out, message: TopicLogSyncMessage<Topic>| async move {
            let payload = frame::sync(&message).ok_or(Unsent)?;
            let bytes = frame(SYNC, &payload).ok_or(Unsent)?;
            out.send(bytes).await.map_err(|_| Unsent)?;
            Ok::<_, Unsent>(out)
        },
    ));
    let mut stream = futures_util::stream::poll_fn(move |context| hearing.poll_recv(context))
        .map(Ok::<_, Infallible>);

    let ended = tokio::select! {
        synced = sync.run(&mut sink, &mut stream) => match synced {
            // The other side closed the sync.
            Ok(()) => Ended::theirs(Why::Closed),
            Err(_) => Ended::ours(Why::Broken),
        },
        ended = hear(home, id, &mut frames, &heard) => ended,
        ended = pass(home, id, &mut events) => ended,
        ended = watch_over(home, them) => ended,
        ended = speak(home, &out) => ended,
    };
    // What the sync took in before it stopped.
    while let Ok(event) = events.try_recv() {
        if let TopicLogSyncEvent::OperationReceived { operation, .. } = event {
            let _ = home.arrived.try_send(Arrived::Entry {
                link: id,
                operation,
            });
        }
    }
    ended
}

/// The sync could not hand a message to the link.
#[derive(Debug)]
struct Unsent;

/// Sorts the frames of a link that said hello: sync messages to the sync,
/// small messages to the party.
async fn hear(
    home: &Shared,
    id: u64,
    frames: &mut mpsc::Receiver<Frame>,
    heard: &mpsc::Sender<TopicLogSyncMessage<Topic>>,
) -> Ended {
    loop {
        let Some(frame) = frames.recv().await else {
            return Ended::theirs(Why::Closed);
        };
        match frame.kind {
            SYNC => match frame::synced(&frame.payload) {
                Some(Synced::Message(message)) => {
                    if heard.send(*message).await.is_err() {
                        return Ended::theirs(Why::Closed);
                    }
                }
                Some(Synced::OtherSession) => {}
                None => return Ended::ours(Why::Broken),
            },
            GOSSIP => {
                if !home.links.hear(id, &frame.payload) {
                    return Ended::ours(Why::Broken);
                }
            }
            BYE => return told(&frame.payload),
            // The hello is said once.
            HELLO | PROOF => return Ended::ours(Why::Broken),
            // A kind of frame a newer app knows.
            _ => {}
        }
    }
}

/// Hands every entry the sync received to the party, where it is checked
/// and stored like one from the network. Waits while the party is behind.
/// The party is also told when the other side has sent all it had.
async fn pass(home: &Shared, id: u64, events: &mut mpsc::Receiver<TopicLogSyncEvent>) -> Ended {
    while let Some(event) = events.recv().await {
        let arrived = match event {
            TopicLogSyncEvent::OperationReceived { operation, .. } => Arrived::Entry {
                link: id,
                operation,
            },
            TopicLogSyncEvent::SyncFinished { .. } => Arrived::Synced,
            _ => continue,
        };
        if home.arrived.send(arrived).await.is_err() {
            return Ended::ours(Why::Closed);
        }
    }
    // The sync is done and dropped its end. It says how it ended itself.
    std::future::pending().await
}

/// Ends the link when a host removes the member at its other end.
async fn watch_over(home: &Shared, them: VerifyingKey) -> Ended {
    let mut changes = home.changed.subscribe();
    loop {
        // The first look is at once, and at the party as it is: a host may
        // have removed the member since the hello.
        changes.borrow_and_update();
        if home.party().removed(&them) {
            return Ended::ours(Why::Removed);
        }
        if changes.changed().await.is_err() {
            return Ended::ours(Why::Closed);
        }
        // Many entries come at once when a device joins. One look will do.
        sleep(LOOK_AFTER).await;
    }
}

/// Says that this device is there, again and again.
async fn speak(home: &Shared, out: &mpsc::Sender<Vec<u8>>) -> Ended {
    loop {
        sleep(home.links.limits.speaks_every).await;
        if let Err(ended) = send(out, HERE, &[]).await {
            return ended;
        }
    }
}
