//! The queue: which tracks are waiting, and in what order.
//!
//! Rules, each chosen so that the result does not depend on arrival order:
//!
//! - A track is queued once any member has added it. The earliest add, by
//!   `(timestamp, id)`, names who added it and when.
//! - A member has one vote per track. Their log is a single chain, so the vote
//!   with the highest `seq` is the one that counts.
//! - A vote for a track nobody added counts for nothing until the add arrives.
//! - Order is score, highest first, then the earliest add.

use std::cmp::Reverse;
use std::collections::BTreeMap;

use p2panda_core::{Hash, VerifyingKey};

/// A Spotify track id: the base-62 id, not the `spotify:track:` URI.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub String);

/// What a member thinks of a queued track.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Vote {
    Up,
    Down,
    /// Takes an earlier vote back.
    Cleared,
}

impl Vote {
    const fn score(self) -> i64 {
        match self {
            Self::Up => 1,
            Self::Down => -1,
            Self::Cleared => 0,
        }
    }
}

/// What a member did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    AddTrack { track: TrackId },
    Vote { track: TrackId, vote: Vote },
}

/// One entry of a member's log, with its signature already checked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Op {
    /// Hash of the signed entry.
    pub id: Hash,
    pub author: VerifyingKey,
    /// Position in the author's own log.
    pub seq: u64,
    /// The author's clock, in microseconds. A claim, not a fact: it only
    /// breaks ties, and `id` breaks the ties that remain.
    pub timestamp: u64,
    pub action: Action,
}

/// A track waiting to be played.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Queued {
    pub track: TrackId,
    pub added_by: VerifyingKey,
    pub score: i64,
}

/// Builds the queue from every operation known so far.
///
/// The same set of operations gives the same queue in any order, and an
/// operation seen twice changes nothing.
pub fn fold<'a>(ops: impl IntoIterator<Item = &'a Op>) -> Vec<Queued> {
    // track -> (timestamp, id, author) of its earliest add
    let mut adds: BTreeMap<&TrackId, (u64, Hash, VerifyingKey)> = BTreeMap::new();
    // (track, voter) -> (seq, vote) of that voter's latest vote
    let mut votes: BTreeMap<(&TrackId, VerifyingKey), (u64, Vote)> = BTreeMap::new();

    for op in ops {
        match &op.action {
            Action::AddTrack { track } => {
                let add = (op.timestamp, op.id, op.author);
                adds.entry(track)
                    .and_modify(|first| {
                        if (add.0, add.1) < (first.0, first.1) {
                            *first = add;
                        }
                    })
                    .or_insert(add);
            }
            Action::Vote { track, vote } => {
                let cast = (op.seq, *vote);
                votes
                    .entry((track, op.author))
                    .and_modify(|latest| {
                        if cast.0 > latest.0 {
                            *latest = cast;
                        }
                    })
                    .or_insert(cast);
            }
        }
    }

    let mut scores: BTreeMap<&TrackId, i64> = BTreeMap::new();
    for ((track, _voter), (_seq, vote)) in &votes {
        *scores.entry(track).or_default() += vote.score();
    }

    let mut queue: Vec<_> = adds
        .into_iter()
        .map(|(track, (timestamp, id, added_by))| {
            let score = scores.get(track).copied().unwrap_or_default();
            (Reverse(score), timestamp, id, track, added_by)
        })
        .collect();
    queue.sort_unstable_by_key(|(score, timestamp, id, _, _)| (*score, *timestamp, *id));

    queue
        .into_iter()
        .map(|(Reverse(score), _, _, track, added_by)| Queued {
            track: track.clone(),
            added_by,
            score,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use p2panda_core::SigningKey;

    use super::*;

    fn member() -> VerifyingKey {
        SigningKey::generate().verifying_key()
    }

    fn track(id: &str) -> TrackId {
        TrackId(id.to_owned())
    }

    fn op(author: VerifyingKey, seq: u64, timestamp: u64, action: Action) -> Op {
        let id = Hash::digest(format!("{}/{seq}", author.to_hex()));
        Op {
            id,
            author,
            seq,
            timestamp,
            action,
        }
    }

    fn add(author: VerifyingKey, seq: u64, timestamp: u64, id: &str) -> Op {
        op(
            author,
            seq,
            timestamp,
            Action::AddTrack { track: track(id) },
        )
    }

    fn vote(author: VerifyingKey, seq: u64, id: &str, vote: Vote) -> Op {
        let action = Action::Vote {
            track: track(id),
            vote,
        };
        op(author, seq, 0, action)
    }

    fn order(queue: &[Queued]) -> Vec<&str> {
        queue.iter().map(|queued| queued.track.0.as_str()).collect()
    }

    /// Every ordering of `items`, by Heap's algorithm.
    fn permutations<T: Clone>(items: &[T]) -> Vec<Vec<T>> {
        fn heap<T: Clone>(k: usize, items: &mut [T], out: &mut Vec<Vec<T>>) {
            if k <= 1 {
                out.push(items.to_vec());
                return;
            }
            for i in 0..k {
                heap(k - 1, items, out);
                let swap = if k % 2 == 0 { i } else { 0 };
                items.swap(swap, k - 1);
            }
        }
        let mut items = items.to_vec();
        let mut out = Vec::new();
        heap(items.len(), &mut items, &mut out);
        out
    }

    #[test]
    fn an_empty_party_has_an_empty_queue() {
        assert_eq!(fold(&[]), vec![], "no operations, no queue");
    }

    #[test]
    fn the_highest_score_plays_next() {
        let (ann, bo) = (member(), member());
        let ops = [
            add(ann, 0, 10, "first"),
            add(ann, 1, 20, "second"),
            vote(bo, 0, "second", Vote::Up),
        ];

        let queue = fold(&ops);

        assert_eq!(order(&queue), ["second", "first"], "the voted track leads");
        assert_eq!(queue[0].score, 1, "one upvote");
        assert_eq!(queue[0].added_by, ann, "the adder is kept");
    }

    #[test]
    fn equal_scores_play_in_the_order_they_were_added() {
        let (ann, bo) = (member(), member());
        let ops = [add(bo, 0, 20, "later"), add(ann, 0, 10, "earlier")];

        assert_eq!(
            order(&fold(&ops)),
            ["earlier", "later"],
            "earliest add first"
        );
    }

    #[test]
    fn a_member_has_one_vote_per_track_and_the_latest_counts() {
        let (ann, bo) = (member(), member());
        let ops = [
            add(ann, 0, 10, "song"),
            vote(bo, 0, "song", Vote::Up),
            vote(bo, 1, "song", Vote::Up),
            vote(bo, 2, "song", Vote::Down),
        ];

        assert_eq!(
            fold(&ops)[0].score,
            -1,
            "three votes by one member count once"
        );
    }

    #[test]
    fn a_cleared_vote_counts_for_nothing() {
        let (ann, bo) = (member(), member());
        let ops = [
            add(ann, 0, 10, "song"),
            vote(bo, 0, "song", Vote::Up),
            vote(bo, 1, "song", Vote::Cleared),
        ];

        assert_eq!(fold(&ops)[0].score, 0, "the vote was taken back");
    }

    #[test]
    fn a_track_added_twice_is_queued_once_under_its_first_adder() {
        let (ann, bo) = (member(), member());
        let ops = [add(bo, 0, 20, "song"), add(ann, 0, 10, "song")];

        let queue = fold(&ops);

        assert_eq!(queue.len(), 1, "one entry for one track");
        assert_eq!(queue[0].added_by, ann, "the earlier add wins");
    }

    #[test]
    fn a_vote_for_a_track_nobody_added_is_not_queued() {
        let bo = member();

        assert_eq!(
            fold(&[vote(bo, 0, "ghost", Vote::Up)]),
            vec![],
            "no add, no entry"
        );
    }

    #[test]
    fn an_operation_seen_twice_changes_nothing() {
        let (ann, bo) = (member(), member());
        let ops = [add(ann, 0, 10, "song"), vote(bo, 0, "song", Vote::Up)];
        let doubled: Vec<Op> = ops.iter().chain(&ops).cloned().collect();

        assert_eq!(fold(&doubled), fold(&ops), "a repeat is ignored");
    }

    #[test]
    fn every_arrival_order_gives_the_same_queue() {
        let (ann, bo, cy) = (member(), member(), member());
        let ops = [
            add(ann, 0, 10, "a"),
            add(bo, 0, 10, "b"),
            add(cy, 0, 30, "a"),
            vote(bo, 1, "a", Vote::Up),
            vote(bo, 2, "a", Vote::Down),
            vote(cy, 1, "b", Vote::Up),
            vote(ann, 1, "c", Vote::Up),
        ];
        let expected = fold(&ops);

        let orders = permutations(&ops);

        assert_eq!(orders.len(), 5040, "all orderings of seven operations");
        for shuffled in orders {
            assert_eq!(fold(&shuffled), expected, "arrival order changed the queue");
        }
    }
}
