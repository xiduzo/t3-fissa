//! A link: two devices of one party joined by a stream of bytes that
//! something else carries: Bluetooth, when two phones are in one room.
//!
//! The node does not know what carries the bytes. It is handed a [`Line`]
//! and whoever carries the bytes keeps the [`Radio`]: what the other device
//! sent goes in there, and what this device says comes out. Two nodes whose
//! radios are joined by a loop in a test are linked like two phones.
//!
//! On a link the devices run the sync that `p2panda-net` runs on the
//! network (`TopicLogSync`), and an entry that arrives is taken in on the
//! same path as one from the network. An entry is checked the same,
//! whichever way it came, and afterwards nothing tells the two apart.
//!
//! What is said, in order:
//!
//! 1. **Hello.** Each side says its version, its party, its key and a
//!    number it made up. Another version or another party ends the link.
//! 2. **Proof.** Each side signs both numbers with its key. A device cannot
//!    claim to be a member it is not.
//! 3. **Sync.** Each side says how far it has every member's log and sends
//!    what the other misses. After that, each new entry is sent as it
//!    comes: one this device wrote, or one it got from another link or from
//!    the network. An entry from a link goes on to the network the same
//!    way.
//!
//! Small messages that are not stored, like the asks and answers of a
//! search, travel beside the sync. A device passes one on to its other
//! links, a few devices far and never twice.
//!
//! All of it is cut into frames (see `frame`). A side sends no more than
//! 16 kB of frames before the other said it took them in, so a radio's own
//! queue stays short.
//!
//! A link says something every few seconds, also when there is nothing to
//! say, and it stays when the network reaches the same member. Both are for
//! the iPhone that is locked in a pocket: iOS stops the app there, its
//! network with it, and wakes it for a moment whenever bytes arrive over
//! Bluetooth. So the phones in a room keep each other awake (ADR-0015).
//!
//! A link is not private: the bytes are not encrypted, and a party is open
//! to whoever has its invite. Entries are signed, so nobody on the way can
//! change one.
//!
//! What ends a link, each said to the other side in a last frame:
//!
//! - the member was **removed** by a host. Their device gets nothing more
//!   of the party, and nothing is taken from it. What they wrote before
//!   still travels between the other devices: the party needs it to know
//!   what they did as a host, and counts none of the rest,
//! - there is **another link** to the same member. The one the lower key
//!   opened stays. When one device opened both, the later one stays,
//! - this device has as many links as it keeps,
//! - the other side sent something that does not read, a frame over the
//!   limit, or an entry that is not what its author signed,
//! - the other side stopped taking bytes, or falls behind further than a
//!   device keeps for it.
//!
//! When a link drops in the middle of a sync, every entry that was stored
//! by then is kept. Nothing of a frame that did not arrive whole is, and
//! nothing that was still on its way through this device. The next link, or
//! the network, brings the rest.

use std::time::Duration;

use p2panda_core::VerifyingKey;
use tokio::sync::{mpsc, watch};

mod frame;
mod links;
mod session;

pub use frame::Side;
pub(crate) use links::{Arrived, Links};

/// How many pieces of bytes wait in each direction before the side that
/// makes them has to wait.
const PIECES: usize = 32;

/// How many bytes of frames a side sends before the other said it took
/// them in. It keeps a radio's own queue short: a phone that queues without
/// end drops the whole connection.
pub(crate) const WINDOW: u64 = 16 * 1024;

/// A side says how far it has read at least this often.
pub(crate) const ACK_EVERY: u64 = 4 * 1024;

/// The node's end of a link: bytes from the other device in, bytes for it
/// out.
pub struct Line {
    heard: mpsc::Receiver<Vec<u8>>,
    said: mpsc::Sender<Vec<u8>>,
}

/// The other end of a [`Line`], for whatever carries the bytes.
pub struct Radio {
    hear: mpsc::Sender<Vec<u8>>,
    say: mpsc::Receiver<Vec<u8>>,
}

/// The link is over: the node takes and gives no more bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Over;

/// A stream of bytes for one link, and the end of it that carries them.
#[must_use]
pub fn line() -> (Line, Radio) {
    let (hear, heard) = mpsc::channel(PIECES);
    let (said, say) = mpsc::channel(PIECES);
    (Line { heard, said }, Radio { hear, say })
}

impl Radio {
    /// Hands the node bytes the other device sent. It waits while the node
    /// is behind, so the radio stops reading and the other device stops
    /// sending.
    ///
    /// # Errors
    ///
    /// When the link is over.
    pub async fn heard(&self, bytes: Vec<u8>) -> Result<(), Over> {
        self.hear.send(bytes).await.map_err(|_| Over)
    }

    /// The next bytes for the other device. `None` when the link is over:
    /// close the connection.
    pub async fn next(&mut self) -> Option<Vec<u8>> {
        self.say.recv().await
    }

    /// The two directions apart, for a radio that reads and writes on
    /// different threads: where bytes from the other device go, and where
    /// the bytes for it come from.
    #[must_use]
    pub fn split(self) -> (mpsc::Sender<Vec<u8>>, mpsc::Receiver<Vec<u8>>) {
        (self.hear, self.say)
    }
}

/// How many links a device keeps, and how patient it is with one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// The most links to members of one party. A phone holds few radio
    /// connections, and shares them with its owner's watch and earphones.
    pub most: usize,
    /// How long the other side may take to say hello and prove its key.
    pub hello_within: Duration,
    /// How long the other side may take no bytes while this one has some
    /// for it.
    pub stalled_after: Duration,
    /// How often this device says that it is there on a link that is
    /// otherwise silent.
    pub speaks_every: Duration,
    /// How many new entries wait for a device that is behind. Past that
    /// its link is ended: the next one starts from what the device has.
    pub behind: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            most: 4,
            hello_within: Duration::from_secs(10),
            stalled_after: Duration::from_secs(30),
            speaks_every: Duration::from_secs(4),
            behind: 1024,
        }
    }
}

/// Why a link ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// What carries the bytes closed it, or the device let the party go.
    Closed,
    /// The other device speaks another version.
    Version,
    /// The other device is in another party.
    OtherParty,
    /// The other device did not prove the key it named.
    Proof,
    /// A host removed the member.
    Removed,
    /// There is another link to the same member.
    Duplicate,
    /// The device has as many links as it keeps.
    Full,
    /// Something was said that does not read, is over a limit, or is not
    /// what its author signed.
    Broken,
    /// The other side took no bytes for too long.
    Stalled,
    /// The other side fell further behind than a device keeps for it.
    Slow,
    /// A reason this version does not know.
    Other,
}

impl Why {
    /// The reason as it is said in the last frame of a link.
    pub(crate) const fn byte(self) -> u8 {
        match self {
            Self::Closed => 0,
            Self::Version => 1,
            Self::OtherParty => 2,
            Self::Proof => 3,
            Self::Removed => 4,
            Self::Duplicate => 5,
            Self::Full => 6,
            Self::Broken => 8,
            Self::Stalled => 9,
            Self::Slow => 10,
            Self::Other => 255,
        }
    }

    pub(crate) const fn from_byte(byte: u8) -> Self {
        match byte {
            0 => Self::Closed,
            1 => Self::Version,
            2 => Self::OtherParty,
            3 => Self::Proof,
            4 => Self::Removed,
            5 => Self::Duplicate,
            6 => Self::Full,
            8 => Self::Broken,
            9 => Self::Stalled,
            10 => Self::Slow,
            _ => Self::Other,
        }
    }

    /// A stable name for the radio to switch on.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Closed => "closed",
            Self::Version => "version",
            Self::OtherParty => "other-party",
            Self::Proof => "proof",
            Self::Removed => "removed",
            Self::Duplicate => "duplicate",
            Self::Full => "full",
            Self::Broken => "broken",
            Self::Stalled => "stalled",
            Self::Slow => "slow",
            Self::Other => "other",
        }
    }
}

/// How a link ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ended {
    pub why: Why,
    /// Whether this device ended it. `false` when the other device did, or
    /// what carries the bytes.
    pub ours: bool,
}

impl Ended {
    pub(crate) const fn ours(why: Why) -> Self {
        Self { why, ours: true }
    }

    pub(crate) const fn theirs(why: Why) -> Self {
        Self { why, ours: false }
    }
}

/// Where a link is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// The two sides are saying hello.
    Opening,
    /// The other side proved to be this member, and the two sync.
    Linked(VerifyingKey),
    Ended(Ended),
}

/// One link of a party, as its opener sees it. Dropping this does not end
/// the link: [`Link::close`] does, and so does leaving the party.
#[derive(Clone)]
pub struct Link {
    id: u64,
    phase: watch::Receiver<Phase>,
    orders: mpsc::Sender<Why>,
}

impl Link {
    /// The number of this link among the links of its party.
    #[must_use]
    pub const fn id(&self) -> u64 {
        self.id
    }

    /// Where the link is now.
    #[must_use]
    pub fn phase(&self) -> Phase {
        ended_if_gone(&self.phase)
    }

    /// The member at the other end, once they proved their key.
    #[must_use]
    pub fn member(&self) -> Option<VerifyingKey> {
        match self.phase() {
            Phase::Linked(member) => Some(member),
            Phase::Opening | Phase::Ended(_) => None,
        }
    }

    /// Waits until the other side proved who it is, or the link ended
    /// before that.
    ///
    /// # Errors
    ///
    /// How the link ended, when it ended first.
    pub async fn linked(&mut self) -> Result<VerifyingKey, Ended> {
        loop {
            match self.phase() {
                Phase::Linked(member) => return Ok(member),
                Phase::Ended(ended) => return Err(ended),
                Phase::Opening => {}
            }
            // An error means the party was let go. The next look says so.
            let _ = self.phase.changed().await;
        }
    }

    /// Waits until the link is over, and says how it ended.
    pub async fn ended(&mut self) -> Ended {
        loop {
            if let Phase::Ended(ended) = self.phase() {
                return ended;
            }
            // An error means the party was let go. The next look says so.
            let _ = self.phase.changed().await;
        }
    }

    /// Ends the link: what carried it is gone, or is not wanted any more.
    pub fn close(&self) {
        // When this fails the link is ending already.
        let _ = self.orders.try_send(Why::Closed);
    }
}

/// The phase of a link, or that it ended when the party it belonged to was
/// let go before the link could say so.
fn ended_if_gone(phase: &watch::Receiver<Phase>) -> Phase {
    let now = *phase.borrow();
    if phase.has_changed().is_err() && !matches!(now, Phase::Ended(_)) {
        return Phase::Ended(Ended::ours(Why::Closed));
    }
    now
}

#[cfg(test)]
pub(crate) mod tests;
