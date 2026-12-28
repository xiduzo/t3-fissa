use std::cell::Cell;
use std::sync::atomic::{AtomicU64, Ordering};

use p2panda_core::SigningKey;

use super::*;

/// One clock for every test member, so a later operation has a later time.
static CLOCK: AtomicU64 = AtomicU64::new(1);

/// A member and their log.
struct Member {
    key: VerifyingKey,
    seq: Cell<u64>,
}

impl Member {
    fn new() -> Self {
        Self {
            key: SigningKey::generate().verifying_key(),
            seq: Cell::new(0),
        }
    }

    fn op(&self, action: Action) -> Op {
        let seq = self.seq.get();
        self.seq.set(seq + 1);
        Op {
            id: Hash::digest(format!("{}/{seq}", self.key.to_hex())),
            author: self.key,
            seq,
            timestamp: CLOCK.fetch_add(1, Ordering::Relaxed),
            action,
        }
    }

    fn add(&self, id: &str) -> Op {
        self.add_for(id, 0)
    }

    fn add_for(&self, id: &str, round: u32) -> Op {
        self.op(Action::AddTrack {
            track: track(id),
            round,
        })
    }

    fn vote(&self, id: &str, round: u32, vote: Vote) -> Op {
        self.op(Action::Vote {
            track: track(id),
            round,
            vote,
        })
    }

    fn up(&self, id: &str) -> Op {
        self.vote(id, 0, Vote::Up)
    }

    fn claim(&self, term: u64) -> Op {
        self.op(Action::ClaimPlayer { term })
    }

    fn started(&self, id: &str, term: u64) -> Op {
        self.op(Action::TrackStarted {
            track: track(id),
            term,
            duration_ms: 180_000,
        })
    }

    fn skip(&self, play: &Op) -> Op {
        self.op(Action::Skip { play: play.id })
    }

    fn take_back(&self, add: &Op) -> Op {
        self.op(Action::RemoveTrack { add: add.id })
    }

    fn spend(&self, amount: u32) -> Op {
        self.op(Action::Spend { amount })
    }

    fn settle(&self, spend: &Op, term: u64, accepted: bool) -> Op {
        self.op(Action::SpendSettled {
            spend: spend.id,
            term,
            accepted,
        })
    }
}

fn track(id: &str) -> TrackId {
    TrackId(id.to_owned())
}

fn order(party: &Party) -> Vec<&str> {
    party
        .queue
        .iter()
        .map(|queued| queued.track.0.as_str())
        .collect()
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
fn an_empty_party_has_no_player_and_nothing_queued() {
    let host = Member::new();

    let party = Party::fold(&Roster::new(host.key), &[]);

    assert_eq!(party.player, None);
    assert_eq!(party.now_playing(), None);
    assert_eq!(party.queue, vec![]);
    assert_eq!(party.balance(&host.key), STARTING_BALANCE);
}

#[test]
fn the_highest_score_plays_next() {
    let (ann, bo) = (Member::new(), Member::new());
    let ops = [ann.add("first"), ann.add("second"), bo.up("second")];

    let party = Party::fold(&Roster::new(ann.key), &ops);

    assert_eq!(order(&party), ["second", "first"]);
    assert_eq!(party.queue[0].score, 1);
    assert_eq!(party.queue[0].added_by, ann.key);
}

#[test]
fn equal_scores_play_longest_waiting_first() {
    let (ann, bo) = (Member::new(), Member::new());
    let earlier = ann.add("earlier");
    let later = bo.add("later");

    let party = Party::fold(&Roster::new(ann.key), &[later, earlier]);

    assert_eq!(order(&party), ["earlier", "later"]);
}

#[test]
fn a_member_has_one_vote_per_track_and_the_latest_counts() {
    let (ann, bo) = (Member::new(), Member::new());
    let ops = [
        ann.add("song"),
        bo.up("song"),
        bo.up("song"),
        bo.vote("song", 0, Vote::Down),
    ];

    let party = Party::fold(&Roster::new(ann.key), &ops);

    assert_eq!(party.queue[0].score, -1);
}

#[test]
fn a_cleared_vote_counts_for_nothing() {
    let (ann, bo) = (Member::new(), Member::new());
    let ops = [
        ann.add("song"),
        bo.up("song"),
        bo.vote("song", 0, Vote::Cleared),
    ];

    let party = Party::fold(&Roster::new(ann.key), &ops);

    assert_eq!(party.queue[0].score, 0);
    assert_eq!(party.balance(&ann.key), STARTING_BALANCE);
}

#[test]
fn an_operation_seen_twice_changes_nothing() {
    let (ann, bo) = (Member::new(), Member::new());
    let roster = Roster::new(ann.key);
    let ops = [ann.add("song"), bo.up("song")];
    let doubled: Vec<Op> = ops.iter().chain(&ops).cloned().collect();

    assert_eq!(Party::fold(&roster, &doubled), Party::fold(&roster, &ops));
}

#[test]
fn a_removed_member_is_not_heard() {
    let (ann, troll) = (Member::new(), Member::new());
    let ops = [
        ann.add("song"),
        troll.add("noise"),
        troll.vote("song", 0, Vote::Down),
    ];

    let party = Party::fold(&Roster::new(ann.key).without(troll.key), &ops);

    assert_eq!(order(&party), ["song"]);
    assert_eq!(party.queue[0].score, 0);
}

#[test]
fn the_owner_cannot_be_removed() {
    let owner = Member::new();
    let roster = Roster::new(owner.key).without(owner.key);

    let party = Party::fold(&roster, &[owner.add("song")]);

    assert_eq!(order(&party), ["song"]);
}

#[test]
fn the_highest_term_names_the_player() {
    let (ann, bo) = (Member::new(), Member::new());
    let ops = [bo.claim(2), ann.claim(1)];

    let party = Party::fold(&Roster::new(ann.key), &ops);

    assert_eq!(
        party.player,
        Some(Player {
            member: bo.key,
            term: 2
        })
    );
}

#[test]
fn two_claims_for_one_term_have_the_same_winner_everywhere() {
    let (ann, bo) = (Member::new(), Member::new());
    let roster = Roster::new(ann.key);
    let (mine, theirs) = (ann.claim(1), bo.claim(1));
    let winner = if mine.id < theirs.id { ann.key } else { bo.key };

    let one_way = Party::fold(&roster, &[mine.clone(), theirs.clone()]);
    let other_way = Party::fold(&roster, &[theirs, mine]);

    assert_eq!(one_way.player.map(|player| player.member), Some(winner));
    assert_eq!(other_way.player.map(|player| player.member), Some(winner));
}

#[test]
fn only_the_holder_of_a_term_says_what_played() {
    let (ann, bo) = (Member::new(), Member::new());
    let roster = Roster::new(ann.key);
    let ops = [ann.add("song"), ann.claim(1), bo.started("song", 1)];

    let party = Party::fold(&roster, &ops);

    assert_eq!(party.plays, vec![], "bo does not hold term 1");

    let ops = [ops.as_slice(), &[ann.started("song", 1)]].concat();
    let party = Party::fold(&roster, &ops);

    assert_eq!(party.plays.len(), 1);
    assert_eq!(party.now_playing().map(|play| play.by), Some(ann.key));
}

#[test]
fn a_played_track_leaves_the_queue_until_someone_wants_it_again() {
    let (ann, bo, cy) = (Member::new(), Member::new(), Member::new());
    let roster = Roster::new(ann.key);
    let mut ops = vec![
        ann.add("song"),
        ann.add("other"),
        bo.up("song"),
        ann.claim(1),
        ann.started("song", 1),
    ];

    let party = Party::fold(&roster, &ops);

    assert_eq!(order(&party), ["other"], "the playing track does not wait");
    assert_eq!(party.round(&track("song")), 1);

    ops.push(ann.started("other", 1));
    let party = Party::fold(&roster, &ops);

    assert_eq!(order(&party), Vec::<&str>::new(), "both tracks have played");

    // A vote for the old round arrives late, and a vote for the new one.
    ops.push(cy.vote("song", 0, Vote::Up));
    let party = Party::fold(&roster, &ops);

    assert_eq!(order(&party), Vec::<&str>::new(), "round 0 is over");

    ops.push(bo.vote("song", 1, Vote::Up));
    let party = Party::fold(&roster, &ops);

    assert_eq!(order(&party), ["song"]);
    assert_eq!(party.queue[0].score, 1, "the score started again from zero");
}

#[test]
fn a_played_track_can_be_added_again() {
    let (ann, bo) = (Member::new(), Member::new());
    let ops = [
        ann.add("song"),
        ann.add("other"),
        ann.claim(1),
        ann.started("song", 1),
        ann.started("other", 1),
        bo.add_for("song", 1),
    ];

    let party = Party::fold(&Roster::new(ann.key), &ops);

    assert_eq!(order(&party), ["song"]);
    assert_eq!(
        party.queue[0].added_by, ann.key,
        "still the first adder's track"
    );
}

#[test]
fn a_track_is_taken_back_by_its_adder_or_a_host_but_not_by_a_guest() {
    let (host, ann, bo) = (Member::new(), Member::new(), Member::new());
    let roster = Roster::new(host.key);
    let added = ann.add("song");

    let by_guest = Party::fold(&roster, &[added.clone(), bo.take_back(&added)]);
    let by_adder = Party::fold(&roster, &[added.clone(), ann.take_back(&added)]);
    let by_host = Party::fold(&roster, &[added.clone(), host.take_back(&added)]);
    let by_co_host = Party::fold(
        &roster.clone().with_co_host(bo.key),
        &[added.clone(), bo.take_back(&added)],
    );

    assert_eq!(order(&by_guest), ["song"]);
    assert_eq!(order(&by_adder), Vec::<&str>::new());
    assert_eq!(order(&by_host), Vec::<&str>::new());
    assert_eq!(order(&by_co_host), Vec::<&str>::new());
}

#[test]
fn a_track_owner_earns_the_votes_others_cast_on_it() {
    let (ann, bo) = (Member::new(), Member::new());
    let ops = [ann.add("song"), bo.up("song"), ann.up("song")];

    let party = Party::fold(&Roster::new(ann.key), &ops);

    assert_eq!(party.queue[0].score, 2, "both votes move the track");
    assert_eq!(party.balance(&ann.key), 51, "only bo's vote pays");
    assert_eq!(party.balance(&bo.key), 50);
}

#[test]
fn a_play_pays_the_score_again_and_a_skip_costs_five() {
    let (host, ann, bo, cy) = (Member::new(), Member::new(), Member::new(), Member::new());
    let roster = Roster::new(host.key);
    let mut ops = vec![ann.add("song"), bo.up("song"), cy.up("song")];

    assert_eq!(Party::fold(&roster, &ops).balance(&ann.key), 52);

    let play = host.started("song", 1);
    ops.extend([host.claim(1), play.clone()]);

    assert_eq!(Party::fold(&roster, &ops).balance(&ann.key), 54);

    ops.push(bo.skip(&play));
    let party = Party::fold(&roster, &ops);

    assert_eq!(party.balance(&ann.key), 54, "a guest cannot skip");
    assert_eq!(party.now_playing().map(|play| play.skipped), Some(false));

    ops.push(host.skip(&play));
    let party = Party::fold(&roster, &ops);

    assert_eq!(party.balance(&ann.key), 49);
    assert_eq!(party.now_playing().map(|play| play.skipped), Some(true));
}

#[test]
fn a_spend_costs_points_only_once_the_player_accepts_it() {
    let (host, bo) = (Member::new(), Member::new());
    let roster = Roster::new(host.key);
    let spend = bo.spend(30);
    let mut ops = vec![host.claim(1), spend.clone()];

    assert_eq!(Party::fold(&roster, &ops).balance(&bo.key), 50);

    ops.push(bo.settle(&spend, 1, true));

    assert_eq!(
        Party::fold(&roster, &ops).balance(&bo.key),
        50,
        "bo is not the player"
    );

    ops.push(host.settle(&spend, 1, true));
    ops.push(host.settle(&spend, 1, false));

    assert_eq!(
        Party::fold(&roster, &ops).balance(&bo.key),
        20,
        "the first answer stands"
    );
}

#[test]
fn a_refused_spend_costs_nothing() {
    let (host, bo) = (Member::new(), Member::new());
    let spend = bo.spend(80);
    let ops = [host.claim(1), spend.clone(), host.settle(&spend, 1, false)];

    let party = Party::fold(&Roster::new(host.key), &ops);

    assert_eq!(party.balance(&bo.key), 50);
}

#[test]
fn every_arrival_order_gives_the_same_party() {
    let (host, ann, bo) = (Member::new(), Member::new(), Member::new());
    let roster = Roster::new(host.key);
    let added = ann.add("a");
    let ops = [
        added.clone(),
        bo.add("b"),
        bo.up("a"),
        host.claim(1),
        bo.claim(1),
        host.started("a", 1),
        bo.started("b", 1),
        ann.vote("a", 1, Vote::Up),
    ];
    let expected = Party::fold(&roster, &ops);

    let orders = permutations(&ops);

    assert_eq!(orders.len(), 40_320, "all orderings of eight operations");
    for shuffled in orders {
        assert_eq!(Party::fold(&roster, &shuffled), expected);
    }
}
