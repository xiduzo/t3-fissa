//! The wire format: an action as a signed entry in a member's log.
//!
//! An entry is a p2panda operation. The header carries the author, the
//! position in their log, a link to the entry before it and the signature.
//! The body is CBOR: the author's clock and the action.
//!
//! The format is a promise between app versions. `the_body_of_a_vote_is_stable`
//! and `the_body_of_an_add_is_stable` fail when it changes. A change that an
//! older app cannot live with raises [`PROTOCOL`].

use p2panda_core::cbor::{decode_cbor, encode_cbor, DecodeError, EncodeError};
use p2panda_core::{
    validate_operation, Body, Hash, Header, HeaderError, Operation, OperationError, SeqNum,
    SigningKey,
};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::op::{Action, Op};

/// The protocol number. Two apps can be at one party when theirs are equal.
/// It is the number in an invite, so every beacon carries it too. A device
/// does not join a party with another number: it says who has to update.
///
/// Raise it by one with a change after which an app from before the change
/// cannot take part:
///
/// - It cannot read an entry: a field of an action was renamed, removed or
///   retyped, or added without a default.
/// - It folds another party from the same entries: a rule changed, or a new
///   action or field decides the queue, the player, the host or the points.
/// - It cannot follow the devices around it: p2panda was raised, or an
///   invite, an ask or a link changed shape.
///
/// Leave it alone when the app from before can do without the change. A new
/// field that is only shown and has a default is such a change (`explicit`
/// on a track). So is a new action that an app can skip and still fold the
/// same queue, player, host and points: [`read`] tells its body apart from
/// a forgery, and the device keeps the entry and passes it on.
///
/// The network id and the lobby's topic never follow this number. They are
/// how an app hears a party it cannot join.
pub const PROTOCOL: u32 = 1;

/// The largest body an entry may have, in bytes. An add with its track info
/// is a few hundred. A device drops anything larger without storing it or
/// passing it on.
pub const MAX_BODY: usize = 4096;

/// What the body of an entry holds.
#[derive(Serialize, Deserialize)]
struct Entry {
    /// The author's clock, in microseconds.
    at: u64,
    action: Action,
}

/// Why a received entry was not read.
#[derive(Debug, Error)]
pub enum ReadError {
    /// The header is malformed, or its author did not sign it.
    #[error("the header is not valid: {0}")]
    Header(#[from] HeaderError),
    /// The body is not the one the header was signed for.
    #[error("the entry is not valid: {0}")]
    Invalid(#[from] OperationError),
    #[error("the entry has no body")]
    NoBody,
    #[error("the body is larger than {MAX_BODY} bytes")]
    TooLarge,
    /// The body is not an action this version knows. A newer app may have
    /// written it: keep the entry and pass it on, and leave it out of the fold.
    #[error("the body is not an action this version knows: {0}")]
    Body(#[from] DecodeError),
}

/// Signs an action as the next entry in a member's log.
///
/// `previous` is the position and id of the entry before it, or `None` for the
/// first one. Send and store `header.encode()` and the body's bytes.
///
/// # Errors
///
/// When the action cannot be encoded.
pub fn write(
    key: &SigningKey,
    previous: Option<(SeqNum, Hash)>,
    at: u64,
    action: Action,
) -> Result<Operation, EncodeError> {
    let body = Body::from_bytes(encode_cbor(&Entry { at, action })?);
    let header = Header::<()>::builder().body(body.as_bytes());
    let header = match previous {
        Some((seq, id)) => header.chain(seq + 1, id),
        None => header,
    };
    Ok(Operation::from_parts(header.build(key, ()), Some(body)))
}

/// Checks a received entry and reads the action out of it.
///
/// It takes bytes on purpose. p2panda checks a signature once, when it decodes
/// a header from bytes, and trusts a `Header` value from then on. Anything
/// from the network or from disk has to come in through here.
///
/// This checks the entry on its own. Whether it follows the entry before it in
/// the author's log is for the store to check.
///
/// # Errors
///
/// When the entry is not what its author signed, or holds no action this
/// version knows.
pub fn read(header: &[u8], body: Option<&[u8]>) -> Result<Op, ReadError> {
    if body.is_some_and(|body| body.len() > MAX_BODY) {
        return Err(ReadError::TooLarge);
    }
    let header = Header::<()>::decode(header)?;
    let operation = Operation::from_parts(header, body.map(Body::from_bytes));
    validate_operation(&operation)?;
    let body = operation.body.as_ref().ok_or(ReadError::NoBody)?;
    let Entry { at, action } = decode_cbor(body.as_bytes())?;
    Ok(Op {
        id: operation.hash,
        author: operation.header.verifying_key,
        seq: u64::from(operation.header.seq_num),
        timestamp: at,
        action,
    })
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;

    use super::*;
    use crate::op::{TrackId, TrackInfo, Vote};

    fn vote() -> Action {
        Action::Vote {
            track: TrackId("4uLU6hMCjMI75M1A2tKUQC".to_owned()),
            round: 0,
            vote: Vote::Up,
        }
    }

    fn written(key: &SigningKey, previous: Option<(SeqNum, Hash)>, action: Action) -> Operation {
        write(key, previous, 1_000, action).expect("an action encodes")
    }

    /// An entry as it travels: header bytes and body bytes.
    fn sent(entry: &Operation) -> (Vec<u8>, Option<Vec<u8>>) {
        (
            entry.header.encode(),
            entry.body.as_ref().map(Body::to_bytes),
        )
    }

    fn received(entry: &Operation) -> Result<Op, ReadError> {
        let (header, body) = sent(entry);
        read(&header, body.as_deref())
    }

    #[test]
    fn what_was_written_is_what_is_read() {
        let key = SigningKey::generate();
        let entry = written(&key, None, vote());

        let op = received(&entry).expect("a fresh entry reads");

        assert_eq!(op.id, entry.hash);
        assert_eq!(op.author, key.verifying_key());
        assert_eq!(op.seq, 0);
        assert_eq!(op.timestamp, 1_000);
        assert_eq!(op.action, vote());
    }

    #[test]
    fn the_next_entry_follows_the_one_before_it() {
        let key = SigningKey::generate();
        let first = written(&key, None, vote());

        let second = written(&key, Some((0, first.hash)), vote());

        assert_eq!(second.header.seq_num, 1);
        assert_eq!(second.header.backlink, Some(first.hash));
        assert_eq!(received(&second).expect("it reads").seq, 1);
    }

    #[test]
    fn a_changed_body_is_refused() {
        let key = SigningKey::generate();
        let mut entry = written(&key, None, vote());
        let other = written(&key, None, Action::ClaimPlayer { term: 1 });

        entry.body = other.body;

        let refused = received(&entry);
        assert!(
            matches!(
                refused,
                Err(ReadError::Invalid(OperationError::PayloadMismatch))
            ),
            "{refused:?}"
        );
    }

    #[test]
    fn an_entry_under_someone_elses_name_is_refused() {
        let mut entry = written(&SigningKey::generate(), None, vote());

        entry.header.verifying_key = SigningKey::generate().verifying_key();

        let refused = received(&entry);
        assert!(
            matches!(
                refused,
                Err(ReadError::Header(HeaderError::InvalidSignature))
            ),
            "{refused:?}"
        );
    }

    #[test]
    fn an_entry_without_its_body_is_refused() {
        let mut entry = written(&SigningKey::generate(), None, vote());

        entry.body = None;

        assert!(matches!(received(&entry), Err(ReadError::NoBody)));
    }

    #[test]
    fn a_body_from_a_newer_version_is_told_apart_from_a_forgery() {
        let key = SigningKey::generate();
        let body = Body::from_bytes(encode_cbor(&("an action from the future", 7)).expect("cbor"));
        let header = Header::<()>::builder()
            .body(body.as_bytes())
            .build(&key, ());

        let entry = Operation::from_parts(header, Some(body));

        assert!(matches!(received(&entry), Err(ReadError::Body(_))));
    }

    #[test]
    fn a_body_over_the_limit_is_refused() {
        let action = Action::AddTrack {
            track: TrackId("song".to_owned()),
            round: 0,
            info: TrackInfo {
                name: "a".repeat(MAX_BODY),
                artists: vec![],
                image: None,
                duration_ms: 1,
                explicit: false,
            },
        };

        let refused = received(&written(&SigningKey::generate(), None, action));

        assert!(matches!(refused, Err(ReadError::TooLarge)), "{refused:?}");
    }

    /// A play written before `progress_ms` existed has no such field. One
    /// written now with no progress has to be the same bytes, so an older
    /// app reads it as it always did.
    #[test]
    fn a_play_with_no_progress_is_written_as_before() {
        let play = |progress_ms| Action::TrackStarted {
            track: TrackId("song".to_owned()),
            term: 1,
            duration_ms: 200,
            progress_ms,
        };
        let body = |action| {
            let entry = written(&SigningKey::generate(), None, action);
            entry.body.expect("a written entry has a body").to_bytes()
        };
        let has_the_field = |body: &[u8]| body.windows(11).any(|part| part == b"progress_ms");

        assert!(!has_the_field(&body(play(0))));
        assert!(has_the_field(&body(play(1_500))));
        let read = received(&written(&SigningKey::generate(), None, play(0)));
        assert_eq!(read.expect("it reads").action, play(0));
    }

    /// An add as an app wrote it before a track said whether it is explicit.
    #[derive(Serialize)]
    struct AddBefore {
        at: u64,
        action: ActionBefore,
    }

    #[derive(Serialize)]
    #[serde(rename_all = "snake_case")]
    enum ActionBefore {
        AddTrack {
            track: TrackId,
            round: u32,
            info: InfoBefore,
        },
    }

    #[derive(Serialize)]
    struct InfoBefore {
        name: String,
        artists: Vec<String>,
        image: Option<String>,
        duration_ms: u32,
    }

    fn add(explicit: bool) -> Action {
        Action::AddTrack {
            track: TrackId("song".to_owned()),
            round: 0,
            info: TrackInfo {
                name: "Song".to_owned(),
                artists: vec!["Someone".to_owned()],
                image: None,
                duration_ms: 200,
                explicit,
            },
        }
    }

    #[test]
    fn an_add_written_without_the_flag_reads_as_not_explicit() {
        let key = SigningKey::generate();
        let before = AddBefore {
            at: 1_000,
            action: ActionBefore::AddTrack {
                track: TrackId("song".to_owned()),
                round: 0,
                info: InfoBefore {
                    name: "Song".to_owned(),
                    artists: vec!["Someone".to_owned()],
                    image: None,
                    duration_ms: 200,
                },
            },
        };
        let body = Body::from_bytes(encode_cbor(&before).expect("cbor"));
        let header = Header::<()>::builder()
            .body(body.as_bytes())
            .build(&key, ());

        let read = received(&Operation::from_parts(header, Some(body)));

        assert_eq!(read.expect("it reads").action, add(false));
    }

    #[test]
    fn the_flag_of_an_explicit_track_travels_with_the_add() {
        let entry = written(&SigningKey::generate(), None, add(true));

        assert_eq!(received(&entry).expect("it reads").action, add(true));
    }

    fn hex_of(action: Action) -> String {
        let entry = written(&SigningKey::generate(), None, action);
        let body = entry.body.expect("a written entry has a body");
        body.as_bytes().iter().fold(String::new(), |mut hex, byte| {
            write!(hex, "{byte:02x}").expect("writing to a string");
            hex
        })
    }

    /// The add is the entry that says how a track is shown. When this fails
    /// on purpose, see [`PROTOCOL`] for whether the number goes up.
    #[test]
    fn the_body_of_an_add_is_stable() {
        assert_eq!(
            hex_of(add(true)),
            "a26261741903e866616374696f6ea1696164645f747261636ba364696e666fa5646e616d6564536f6e6765696d616765f667617274697374738167536f6d656f6e65686578706c69636974f56b6475726174696f6e5f6d7318c865726f756e640065747261636b64736f6e67"
        );
    }

    /// When this fails on purpose, an app from before no longer reads a
    /// vote: raise [`PROTOCOL`].
    #[test]
    fn the_body_of_a_vote_is_stable() {
        assert_eq!(
            hex_of(vote()),
            "a26261741903e866616374696f6ea164766f7465a364766f746562757065726f756e640065747261636b7634754c5536684d436a4d4937354d314132744b555143"
        );
    }
}
