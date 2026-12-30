//! What travels on a link: frames.
//!
//! A frame is one byte that says what it is, four bytes of length (big
//! endian) and that many bytes of payload. A link is a stream of them in
//! each direction. A frame of a kind this version does not know is skipped,
//! so a newer app can say more.
//!
//! The format is a promise between app versions, like the entries are. The
//! tests of this module fail when it changes.

use p2panda_core::{Hash, Signature, SigningKey, Topic, VerifyingKey};
use p2panda_sync::protocols::TopicLogSyncMessage;

/// The largest payload a frame may have. The largest thing a device says is
/// how far it has every member's log: about 70 bytes a member. An entry is
/// a few hundred bytes and never over five thousand.
pub(crate) const MAX_PAYLOAD: usize = 65_536;

/// The bytes of a frame before its payload.
pub(crate) const HEAD: usize = 5;

/// The version of what is said on a link. A device ends a link with a
/// device that says another one.
pub(crate) const VERSION: u8 = 1;

pub(crate) const HELLO: u8 = 1;
pub(crate) const PROOF: u8 = 2;
pub(crate) const SYNC: u8 = 3;
pub(crate) const GOSSIP: u8 = 4;
pub(crate) const ACK: u8 = 5;
pub(crate) const BYE: u8 = 6;
/// Nothing but a sign of life. Whoever hears it has nothing to do.
pub(crate) const HERE: u8 = 7;

const KEY: usize = 32;
const NONCE: usize = 16;
const SIGNATURE: usize = 64;

/// What the signature of a proof starts with, so it cannot be mistaken for
/// a signature of anything else this key signs.
const SIGNED_AS: &[u8] = b"fissa/link/1";

/// One frame as it was read.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Frame {
    pub(crate) kind: u8,
    pub(crate) payload: Vec<u8>,
}

impl Frame {
    /// How many bytes the frame took on the link.
    pub(crate) fn size(&self) -> u64 {
        (HEAD + self.payload.len()) as u64
    }
}

/// A frame as it is sent. `None` when the payload is over the limit.
pub(crate) fn frame(kind: u8, payload: &[u8]) -> Option<Vec<u8>> {
    if payload.len() > MAX_PAYLOAD {
        return None;
    }
    let length = u32::try_from(payload.len()).ok()?;
    let mut bytes = Vec::with_capacity(HEAD + payload.len());
    bytes.push(kind);
    bytes.extend_from_slice(&length.to_be_bytes());
    bytes.extend_from_slice(payload);
    Some(bytes)
}

/// A frame announced more payload than a frame may have.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct TooLarge(pub(crate) usize);

/// Cuts a stream of bytes into frames. The bytes come in pieces of any
/// size: a radio does not keep frames whole.
#[derive(Default)]
pub(crate) struct Parser {
    held: Vec<u8>,
}

impl Parser {
    pub(crate) fn take(&mut self, bytes: &[u8]) {
        self.held.extend_from_slice(bytes);
    }

    /// The next whole frame, or `None` when more bytes have to come first.
    /// The length is checked before the payload is waited for, so a device
    /// cannot make this one hold more than one frame.
    pub(crate) fn next(&mut self) -> Result<Option<Frame>, TooLarge> {
        let Some((head, rest)) = self.held.split_first_chunk::<HEAD>() else {
            return Ok(None);
        };
        let length = u32::from_be_bytes([head[1], head[2], head[3], head[4]]) as usize;
        if length > MAX_PAYLOAD {
            return Err(TooLarge(length));
        }
        if rest.len() < length {
            return Ok(None);
        }
        let frame = Frame {
            kind: head[0],
            payload: rest[..length].to_vec(),
        };
        self.held.drain(..HEAD + length);
        Ok(Some(frame))
    }
}

/// The first thing each side says: which version it speaks, which party it
/// is in, who it is, and a number made up for this link.
///
/// The number starts with the device's clock and ends with eight bytes of
/// chance. No two links have the same one, and of two links a device
/// opened, the later one has the higher number.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Hello {
    pub(crate) version: u8,
    pub(crate) party: Topic,
    pub(crate) member: VerifyingKey,
    pub(crate) nonce: [u8; NONCE],
}

impl Hello {
    /// `at` is the device's clock, in microseconds.
    pub(crate) fn new(party: Topic, member: VerifyingKey, at: u64) -> Self {
        let mut nonce = [0; NONCE];
        nonce[..8].copy_from_slice(&at.to_be_bytes());
        nonce[8..].copy_from_slice(&Topic::random().as_bytes()[..8]);
        Self {
            version: VERSION,
            party,
            member,
            nonce,
        }
    }

    pub(crate) fn bytes(&self) -> Vec<u8> {
        let mut bytes = vec![self.version];
        bytes.extend_from_slice(self.party.as_bytes());
        bytes.extend_from_slice(self.member.as_bytes());
        bytes.extend_from_slice(&self.nonce);
        bytes
    }

    /// Reads a hello. Bytes after the ones this version knows are left
    /// alone: a newer app may say more.
    pub(crate) fn read(payload: &[u8]) -> Option<Self> {
        let (&version, rest) = payload.split_first()?;
        let (party, rest) = rest.split_first_chunk::<KEY>()?;
        let (member, rest) = rest.split_first_chunk::<KEY>()?;
        let (nonce, _) = rest.split_first_chunk::<NONCE>()?;
        Some(Self {
            version,
            party: Topic::from(*party),
            member: VerifyingKey::from_bytes(member).ok()?,
            nonce: *nonce,
        })
    }
}

/// Which side of a link a device is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// This device opened the link.
    Dialed,
    /// The other device opened it.
    Answered,
}

impl Side {
    pub(crate) const fn other(self) -> Self {
        match self {
            Self::Dialed => Self::Answered,
            Self::Answered => Self::Dialed,
        }
    }
}

/// What a side signs to show it holds the key it named: the party, both
/// made-up numbers and which side it is. The numbers are new for every
/// link, so a proof heard on one link is worth nothing on another, and the
/// side keeps a device from handing a proof back to who made it.
fn proven(party: &Topic, dialer: &[u8; NONCE], answerer: &[u8; NONCE], by: Side) -> Vec<u8> {
    let side: &[u8] = match by {
        Side::Dialed => &[0],
        Side::Answered => &[1],
    };
    [SIGNED_AS, party.as_bytes(), dialer, answerer, side].concat()
}

/// The numbers of both hellos, the dialer's first.
fn nonces<'a>(
    side: Side,
    mine: &'a Hello,
    theirs: &'a Hello,
) -> (&'a [u8; NONCE], &'a [u8; NONCE]) {
    match side {
        Side::Dialed => (&mine.nonce, &theirs.nonce),
        Side::Answered => (&theirs.nonce, &mine.nonce),
    }
}

/// This device's proof, as the payload of a frame. `side` is the side this
/// device is on.
pub(crate) fn prove(key: &SigningKey, side: Side, mine: &Hello, theirs: &Hello) -> Vec<u8> {
    let (dialer, answerer) = nonces(side, mine, theirs);
    key.sign(&proven(&mine.party, dialer, answerer, side))
        .to_bytes()
        .to_vec()
}

/// Whether the other device's proof holds. `side` is the side this device
/// is on.
pub(crate) fn proves(payload: &[u8], side: Side, mine: &Hello, theirs: &Hello) -> bool {
    let Some((signature, _)) = payload.split_first_chunk::<SIGNATURE>() else {
        return false;
    };
    let (dialer, answerer) = nonces(side, mine, theirs);
    theirs.member.verify(
        &proven(&mine.party, dialer, answerer, side.other()),
        &Signature::from_bytes(signature),
    )
}

/// The one session a link runs. The byte is there so that a later version
/// can start sync again on a link without opening a new one.
const SESSION: u8 = 0;

/// A message of the sync protocol, as the payload of a frame: the session
/// and the message in postcard, as `p2panda-net` writes it on the network.
pub(crate) fn sync(message: &TopicLogSyncMessage<Topic>) -> Option<Vec<u8>> {
    let mut bytes = vec![SESSION];
    bytes.extend_from_slice(&postcard::to_allocvec(message).ok()?);
    Some(bytes)
}

/// What a sync frame holds.
pub(crate) enum Synced {
    Message(Box<TopicLogSyncMessage<Topic>>),
    /// A frame of a session this version does not run. It is skipped.
    OtherSession,
}

/// Reads a sync frame. `None` when it does not read as a message.
pub(crate) fn synced(payload: &[u8]) -> Option<Synced> {
    let (&session, message) = payload.split_first()?;
    if session != SESSION {
        return Some(Synced::OtherSession);
    }
    let message = postcard::from_bytes(message).ok()?;
    Some(Synced::Message(Box::new(message)))
}

/// A small message that is not stored, as the payload of a frame: which
/// channel it is said on, how many more devices may pass it on, and the
/// message.
pub(crate) fn gossip(channel: u8, hops: u8, message: &[u8]) -> Vec<u8> {
    let mut bytes = vec![channel, hops];
    bytes.extend_from_slice(message);
    bytes
}

/// Reads a gossip frame: its channel, how many more devices may pass it
/// on, and the message.
pub(crate) fn gossiped(payload: &[u8]) -> Option<(u8, u8, &[u8])> {
    let (&[channel, hops], message) = payload.split_first_chunk::<2>()?;
    Some((channel, hops, message))
}

/// What names a gossip message: no device passes the same one on twice.
pub(crate) fn named(channel: u8, message: &[u8]) -> Hash {
    Hash::digest([&[channel], message].concat())
}

/// How many bytes of frames a side has taken in, as the payload of a frame.
pub(crate) fn ack(received: u64) -> Vec<u8> {
    received.to_be_bytes().to_vec()
}

pub(crate) fn acked(payload: &[u8]) -> Option<u64> {
    let (received, _) = payload.split_first_chunk::<8>()?;
    Some(u64::from_be_bytes(*received))
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;

    use p2panda_sync::protocols::LogSyncMessage;

    use super::*;

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().fold(String::new(), |mut hex, byte| {
            write!(hex, "{byte:02x}").expect("writing to a string");
            hex
        })
    }

    #[test]
    fn a_frame_is_its_kind_its_length_and_its_payload() {
        assert_eq!(
            frame(SYNC, b"abc").expect("a small frame"),
            [3, 0, 0, 0, 3, b'a', b'b', b'c']
        );
        assert_eq!(frame(BYE, &[]).expect("an empty frame"), [6, 0, 0, 0, 0]);
    }

    #[test]
    fn a_payload_over_the_limit_is_not_framed() {
        assert!(frame(SYNC, &vec![0; MAX_PAYLOAD]).is_some());
        assert!(frame(SYNC, &vec![0; MAX_PAYLOAD + 1]).is_none());
    }

    #[test]
    fn frames_are_read_whole_however_the_bytes_are_cut() {
        let sent = [
            frame(HELLO, b"one").expect("a frame"),
            frame(SYNC, &[]).expect("a frame"),
            frame(200, b"three").expect("a frame"),
        ]
        .concat();

        for piece in [1, 2, 5, 7, sent.len()] {
            let mut parser = Parser::default();
            let mut read = Vec::new();
            for bytes in sent.chunks(piece) {
                parser.take(bytes);
                while let Some(frame) = parser.next().expect("no frame is too large") {
                    read.push((frame.kind, frame.payload));
                }
            }
            assert_eq!(
                read,
                [
                    (HELLO, b"one".to_vec()),
                    (SYNC, vec![]),
                    (200, b"three".to_vec())
                ],
                "in pieces of {piece}"
            );
        }
    }

    #[test]
    fn a_frame_that_announces_too_much_is_refused_before_its_payload_comes() {
        let mut parser = Parser::default();
        let too_much = u32::try_from(MAX_PAYLOAD + 1).expect("fits");

        parser.take(&[SYNC]);
        parser.take(&too_much.to_be_bytes());

        assert_eq!(parser.next(), Err(TooLarge(MAX_PAYLOAD + 1)));
    }

    #[test]
    fn a_hello_reads_back_and_may_grow() {
        let key = SigningKey::generate();
        let hello = Hello::new(Topic::from([7; 32]), key.verifying_key(), 1);

        let mut bytes = hello.bytes();
        assert_eq!(bytes.len(), 81);
        assert_eq!(Hello::read(&bytes), Some(hello.clone()));

        bytes.extend_from_slice(b"said by a newer app");
        assert_eq!(Hello::read(&bytes), Some(hello));
        assert_eq!(Hello::read(&bytes[..80]), None);
    }

    #[test]
    fn two_hellos_do_not_use_the_same_number_and_the_later_one_has_the_higher() {
        let key = SigningKey::generate().verifying_key();
        let party = Topic::from([7; 32]);

        let at_once = (Hello::new(party, key, 5), Hello::new(party, key, 5));
        assert_ne!(at_once.0.nonce, at_once.1.nonce);
        assert!(Hello::new(party, key, 6).nonce > at_once.0.nonce);
        assert!(Hello::new(party, key, 6).nonce > at_once.1.nonce);
        assert!(Hello::new(party, key, 1 << 40).nonce > Hello::new(party, key, 255).nonce);
    }

    /// Both sides of one link, and what each says to prove its key.
    struct Shaken {
        dialer: (SigningKey, Hello),
        answerer: (SigningKey, Hello),
    }

    impl Shaken {
        fn new() -> Self {
            let party = Topic::from([7; 32]);
            let side = || {
                let key = SigningKey::generate();
                let hello = Hello::new(party, key.verifying_key(), 1);
                (key, hello)
            };
            Self {
                dialer: side(),
                answerer: side(),
            }
        }

        fn dialers_proof(&self) -> Vec<u8> {
            prove(
                &self.dialer.0,
                Side::Dialed,
                &self.dialer.1,
                &self.answerer.1,
            )
        }

        fn answerers_proof(&self) -> Vec<u8> {
            prove(
                &self.answerer.0,
                Side::Answered,
                &self.answerer.1,
                &self.dialer.1,
            )
        }
    }

    #[test]
    fn each_side_proves_its_key_to_the_other() {
        let link = Shaken::new();

        assert!(proves(
            &link.dialers_proof(),
            Side::Answered,
            &link.answerer.1,
            &link.dialer.1
        ));
        assert!(proves(
            &link.answerers_proof(),
            Side::Dialed,
            &link.dialer.1,
            &link.answerer.1
        ));
    }

    #[test]
    fn a_proof_handed_back_to_who_made_it_does_not_hold() {
        let link = Shaken::new();
        // Someone without a key of their own says the dialer's hello back
        // to it, and then the proof the dialer answers that with.
        let echo = link.dialer.1.clone();
        let proof = prove(&link.dialer.0, Side::Dialed, &link.dialer.1, &echo);

        assert!(!proves(&proof, Side::Dialed, &link.dialer.1, &echo));
    }

    #[test]
    fn a_proof_from_another_link_does_not_hold() {
        let (first, mut second) = (Shaken::new(), Shaken::new());
        // The same member dials again, and someone answers with what the
        // answerer said the first time.
        second.dialer.0 = first.dialer.0.clone();
        second.dialer.1.member = first.dialer.1.member;

        assert!(!proves(
            &first.answerers_proof(),
            Side::Dialed,
            &second.dialer.1,
            &first.answerer.1
        ));
    }

    #[test]
    fn a_proof_under_someone_elses_name_does_not_hold() {
        let link = Shaken::new();
        let mut claimed = link.answerer.1.clone();
        claimed.member = SigningKey::generate().verifying_key();

        assert!(!proves(
            &link.answerers_proof(),
            Side::Dialed,
            &link.dialer.1,
            &claimed
        ));
        assert!(!proves(b"short", Side::Dialed, &link.dialer.1, &claimed));
    }

    #[test]
    fn a_sync_message_reads_back() {
        let message = TopicLogSyncMessage::<Topic>::Sync(LogSyncMessage::PreSync {
            total_operations: 3,
            total_bytes: 900,
        });

        let payload = sync(&message).expect("it encodes");

        assert!(
            matches!(synced(&payload), Some(Synced::Message(read)) if *read == message),
            "{}",
            hex(&payload)
        );
    }

    #[test]
    fn a_sync_frame_of_another_session_is_told_apart_from_a_broken_one() {
        let mut payload =
            sync(&TopicLogSyncMessage::<Topic>::Close).expect("a close message encodes");

        payload[0] = 1;
        assert!(matches!(synced(&payload), Some(Synced::OtherSession)));

        assert!(synced(&[SESSION, 0xff, 0xff, 0xff]).is_none());
        assert!(synced(&[]).is_none());
    }

    #[test]
    fn the_bytes_of_a_sync_frame_are_stable() {
        let done = TopicLogSyncMessage::<Topic>::Sync(LogSyncMessage::Done);
        let entry = TopicLogSyncMessage::<Topic>::Live((vec![1, 2, 3], Some(vec![4, 5])));

        assert_eq!(hex(&sync(&done).expect("it encodes")), "000003");
        assert_eq!(
            hex(&sync(&entry).expect("it encodes")),
            "00010301020301020405"
        );
        assert_eq!(
            hex(&sync(&TopicLogSyncMessage::<Topic>::Close).expect("it encodes")),
            "0002"
        );
    }

    #[test]
    fn gossip_and_acks_read_back() {
        assert_eq!(
            gossiped(&gossip(0, 3, b"ask")),
            Some((0, 3, b"ask".as_slice()))
        );
        assert_eq!(gossiped(&[0]), None);
        assert_ne!(named(0, b"ask"), named(1, b"ask"));
        assert_eq!(acked(&ack(70_000)), Some(70_000));
        assert_eq!(hex(&ack(258)), "0000000000000102");
        assert_eq!(acked(&[1, 2, 3]), None);
    }
}
