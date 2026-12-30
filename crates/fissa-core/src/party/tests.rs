use super::*;
use crate::op::{Ending, HostAction, Purchase, Rules};
use crate::testing::{track, Member};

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

    let party = Party::fold(&host.key, &[]);

    assert_eq!(party.player, None);
    assert_eq!(party.now_playing(), None);
    assert_eq!(party.queue, vec![]);
    assert_eq!(party.balance(&host.key), STARTING_BALANCE);
}

#[test]
fn the_highest_score_plays_next() {
    let (ann, bo) = (Member::new(), Member::new());
    let ops = [ann.add("first"), ann.add("second"), bo.up("second")];

    let party = Party::fold(&ann.key, &ops);

    assert_eq!(order(&party), ["second", "first"]);
    assert_eq!(party.queue[0].score, 1);
    assert_eq!(party.queue[0].added_by, ann.key);
}

#[test]
fn equal_scores_play_longest_waiting_first() {
    let (ann, bo) = (Member::new(), Member::new());
    let earlier = ann.add("earlier");
    let later = bo.add("later");

    let party = Party::fold(&ann.key, &[later, earlier]);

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

    let party = Party::fold(&ann.key, &ops);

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

    let party = Party::fold(&ann.key, &ops);

    assert_eq!(party.queue[0].score, 0);
    assert_eq!(party.balance(&ann.key), STARTING_BALANCE);
}

#[test]
fn an_operation_seen_twice_changes_nothing() {
    let (ann, bo) = (Member::new(), Member::new());
    let roster = ann.key;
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

    let heard = Party::fold(&ann.key, &ops);
    assert_eq!(order(&heard), ["noise", "song"]);
    assert!(!heard.removed(&troll.key));

    let mut ops = ops.to_vec();
    ops.push(ann.host(0, HostAction::Remove { member: troll.key }));
    let party = Party::fold(&ann.key, &ops);

    assert_eq!(order(&party), ["song"]);
    assert_eq!(party.queue[0].score, 0);
    assert!(party.removed(&troll.key));
    assert!(!party.removed(&ann.key));
}

#[test]
fn the_host_cannot_be_removed() {
    let (owner, guest) = (Member::new(), Member::new());
    let ops = [
        owner.add("song"),
        owner.host(0, HostAction::Remove { member: owner.key }),
        guest.host(0, HostAction::Remove { member: owner.key }),
    ];

    let party = Party::fold(&owner.key, &ops);

    assert_eq!(order(&party), ["song"]);
    assert!(!party.removed(&owner.key));
}

#[test]
fn the_highest_term_names_the_player() {
    let (ann, bo) = (Member::new(), Member::new());
    let ops = [bo.claim(2), ann.claim(1)];

    let party = Party::fold(&ann.key, &ops);

    let player = party.player.expect("someone claimed");
    assert_eq!((player.member, player.term), (bo.key, 2));
}

#[test]
fn two_claims_for_one_term_have_the_same_winner_everywhere() {
    let (ann, bo) = (Member::new(), Member::new());
    let roster = ann.key;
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
    let roster = ann.key;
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
    let roster = ann.key;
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

    let party = Party::fold(&ann.key, &ops);

    assert_eq!(order(&party), ["song"]);
    assert_eq!(party.queue[0].added_by, bo.key, "this round it is theirs");
}

#[test]
fn a_track_is_taken_back_by_its_adder_or_the_host_but_not_by_a_guest() {
    let (host, ann, bo) = (Member::new(), Member::new(), Member::new());
    let roster = host.key;
    let added = ann.add("song");

    let by_guest = Party::fold(&roster, &[added.clone(), bo.take_back(&added)]);
    let by_adder = Party::fold(&roster, &[added.clone(), ann.take_back(&added)]);
    let as_host = host.host(0, HostAction::RemoveTrack { add: added.id });
    let by_host = Party::fold(&roster, &[added.clone(), as_host]);
    let as_if_host = bo.host(0, HostAction::RemoveTrack { add: added.id });
    let by_pretender = Party::fold(&roster, &[added.clone(), as_if_host]);

    assert_eq!(order(&by_guest), ["song"]);
    assert_eq!(order(&by_adder), Vec::<&str>::new());
    assert_eq!(order(&by_host), Vec::<&str>::new());
    assert_eq!(order(&by_pretender), ["song"]);
}

#[test]
fn a_track_owner_earns_the_votes_others_cast_on_it() {
    let (ann, bo) = (Member::new(), Member::new());
    let ops = [ann.add("song"), bo.up("song"), ann.up("song")];

    let party = Party::fold(&ann.key, &ops);

    assert_eq!(party.queue[0].score, 2, "both votes move the track");
    assert_eq!(party.balance(&ann.key), 51, "only bo's vote pays");
    assert_eq!(party.balance(&bo.key), 50);
}

#[test]
fn a_play_pays_the_score_again_and_a_skip_costs_five() {
    let (host, ann, bo, cy) = (Member::new(), Member::new(), Member::new(), Member::new());
    let roster = host.key;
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
    let roster = host.key;
    let spend = bo.spend(Purchase::ExtraSpot);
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
        35,
        "the first answer stands"
    );
}

#[test]
fn a_refused_spend_costs_nothing() {
    let (host, bo) = (Member::new(), Member::new());
    let spend = bo.spend(Purchase::ExtraSpot);
    let ops = [host.claim(1), spend.clone(), host.settle(&spend, 1, false)];

    let party = Party::fold(&host.key, &ops);

    assert_eq!(party.balance(&bo.key), 50);
}

#[test]
fn every_arrival_order_gives_the_same_party() {
    let (host, ann, bo) = (Member::new(), Member::new(), Member::new());
    let roster = host.key;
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

#[test]
fn a_track_is_shown_as_its_owner_added_it() {
    let (ann, bo) = (Member::new(), Member::new());
    let ops = [ann.add("song"), bo.vote("ghost", 0, Vote::Up)];

    let party = Party::fold(&ann.key, &ops);

    assert_eq!(
        party.info(&track("song")).map(|info| info.name.as_str()),
        Some("song")
    );
    assert_eq!(party.info(&track("ghost")), None, "nobody added it");
}

#[test]
fn a_member_sees_their_own_vote_for_the_current_round_only() {
    let (ann, bo) = (Member::new(), Member::new());
    let mut ops = vec![ann.add("song"), ann.add("other"), bo.up("song")];
    let roster = ann.key;

    let party = Party::fold(&roster, &ops);

    assert_eq!(party.vote(&bo.key, &track("song")), Some(Vote::Up));
    assert_eq!(party.vote(&ann.key, &track("song")), None);

    ops.extend([ann.claim(1), ann.started("song", 1)]);
    let party = Party::fold(&roster, &ops);

    assert_eq!(party.vote(&bo.key, &track("song")), None, "a new round");
}

const MINUTE: u64 = 60_000_000;

fn hand_over(to: &Member) -> HostAction {
    HostAction::HandOver { to: to.key }
}

fn named(name: &str) -> HostAction {
    HostAction::SetRules(Rules {
        name: name.to_owned(),
        ..Rules::default()
    })
}

#[test]
fn the_member_who_started_the_party_is_its_first_host() {
    let owner = Member::new();

    let party = Party::fold(&owner.key, &[]);

    assert_eq!(party.host.member, owner.key);
    assert_eq!(party.host.term, 0);
    assert_eq!(party.rules, Rules::default());
}

#[test]
fn a_host_hands_over_and_then_has_no_say() {
    let (mila, noor) = (Member::new(), Member::new());
    let ops = [
        mila.host(0, named("Mila's kitchen")),
        mila.host(0, hand_over(&noor)),
        mila.host(0, named("Still mine")),
        mila.host(1, named("Taken back")),
    ];

    let party = Party::fold(&mila.key, &ops);

    assert_eq!(party.host.member, noor.key);
    assert_eq!(party.host.term, 1);
    assert_eq!(party.host.made_by.map(|(by, _)| by), Some(mila.key));
    assert_eq!(party.rules.name, "Mila's kitchen");
}

#[test]
fn only_the_first_hand_over_of_a_term_counts() {
    let (mila, noor, ayo) = (Member::new(), Member::new(), Member::new());
    let ops = [
        mila.host(0, hand_over(&noor)),
        mila.host(0, hand_over(&ayo)),
    ];

    for ops in permutations(&ops) {
        assert_eq!(Party::fold(&mila.key, &ops).host.member, noor.key);
    }
}

#[test]
fn a_guest_cannot_act_as_host_or_take_the_party() {
    let (mila, noor, troll) = (Member::new(), Member::new(), Member::new());
    let ops = [
        mila.add("song"),
        troll.host(0, hand_over(&troll)),
        troll.host(1, named("Mine now")),
        troll.host(0, HostAction::Remove { member: noor.key }),
        noor.add("other"),
    ];

    let party = Party::fold(&mila.key, &ops);

    assert_eq!(party.host.member, mila.key);
    assert_eq!(party.rules.name, "");
    assert_eq!(order(&party), ["song", "other"]);
}

#[test]
fn the_new_host_sets_the_rules_and_the_latest_ones_count() {
    let (mila, noor) = (Member::new(), Member::new());
    let ops = [
        mila.host(0, named("Kitchen")),
        mila.host(0, hand_over(&noor)),
        noor.host(1, named("Living room")),
        noor.host(1, named("Balcony")),
    ];

    for ops in permutations(&ops) {
        assert_eq!(Party::fold(&mila.key, &ops).rules.name, "Balcony");
    }
}

#[test]
fn a_removed_host_still_handed_the_party_over() {
    let (mila, noor) = (Member::new(), Member::new());
    let ops = [
        mila.add("hers"),
        mila.host(0, hand_over(&noor)),
        noor.host(1, HostAction::Remove { member: mila.key }),
    ];

    let party = Party::fold(&mila.key, &ops);

    assert_eq!(party.host.member, noor.key);
    assert_eq!(order(&party), Vec::<&str>::new());
}

#[test]
fn members_are_here_from_their_hello_until_they_leave() {
    let (mila, noor) = (Member::new(), Member::new());
    let ops = [
        mila.hello("Mila"),
        noor.hello("Noor"),
        noor.hello("Noor B"),
        noor.leave(true),
    ];

    for ops in permutations(&ops) {
        let party = Party::fold(&mila.key, &ops);
        let shown: Vec<(&str, bool)> = party
            .members
            .iter()
            .map(|member| (member.name.as_str(), member.here))
            .collect();
        assert_eq!(shown, [("Mila", true), ("Noor B", false)]);
    }
}

#[test]
fn a_member_who_comes_back_is_here_again() {
    let (mila, noor) = (Member::new(), Member::new());
    let ops = [noor.hello("Noor"), noor.leave(true), noor.hello("Noor")];

    let party = Party::fold(&mila.key, &ops);

    assert!(party.member(&noor.key).is_some_and(|member| member.here));
}

#[test]
fn going_home_takes_your_tracks_along_only_if_you_say_so() {
    let (mila, noor, ayo) = (Member::new(), Member::new(), Member::new());
    let ops = [
        noor.add("stays"),
        noor.leave(true),
        ayo.add("goes"),
        ayo.leave(false),
        ayo.hello("Ayo"),
        ayo.add("new"),
    ];

    let party = Party::fold(&mila.key, &ops);

    assert_eq!(order(&party), ["stays", "new"]);
}

#[test]
fn a_long_name_is_cut() {
    let mila = Member::new();
    let long = "x".repeat(200);

    let party = Party::fold(&mila.key, &[mila.hello(&long), mila.host(0, named(&long))]);

    assert_eq!(party.members[0].name.len(), NAME_LENGTH);
    assert_eq!(party.rules.name.len(), NAME_LENGTH);
}

#[test]
fn a_dropped_track_leaves_the_queue_and_starts_again_for_whoever_adds_it() {
    let (mila, noor, ayo) = (Member::new(), Member::new(), Member::new());
    let mut ops = vec![
        mila.claim(1),
        noor.add("song"),
        ayo.vote("song", 0, Vote::Down),
        mila.dropped("song", 1),
    ];

    let party = Party::fold(&mila.key, &ops);
    assert_eq!(order(&party), Vec::<&str>::new());
    assert_eq!(party.dropped.len(), 1);
    assert_eq!(party.dropped[0].added_by, Some(noor.key));
    assert_eq!(party.round(&track("song")), 1);

    ops.push(ayo.add_for("song", 1));
    let party = Party::fold(&mila.key, &ops);
    assert_eq!(order(&party), ["song"]);
    assert_eq!(party.queue[0].added_by, ayo.key, "it is theirs this round");
    assert_eq!(party.queue[0].score, 0);
}

#[test]
fn only_the_player_drops_a_track() {
    let (mila, noor) = (Member::new(), Member::new());
    let ops = [mila.claim(1), noor.add("song"), noor.dropped("song", 1)];

    let party = Party::fold(&mila.key, &ops);

    assert_eq!(order(&party), ["song"]);
}

#[test]
fn a_member_uses_a_spot_for_an_hour_with_each_add() {
    let (mila, noor) = (Member::new(), Member::new());
    let add = |id: &str, minute: u64| {
        noor.op_at(
            minute * MINUTE,
            Action::AddTrack {
                track: track(id),
                round: 0,
                info: crate::testing::info(id),
            },
        )
    };
    let rules = HostAction::SetRules(Rules {
        spots_per_hour: 2,
        ..Rules::default()
    });
    let ops = [
        mila.host(0, rules),
        add("a", 10),
        add("b", 30),
        add("c", 50),
    ];
    let party = Party::fold(&mila.key, &ops);

    let at_55 = party.spots(&noor.key, 55 * MINUTE);
    assert_eq!((at_55.used, at_55.limit), (3, 2));
    assert_eq!(at_55.frees_at, Some(90 * MINUTE), "when b is an hour old");

    let at_95 = party.spots(&noor.key, 95 * MINUTE);
    assert_eq!((at_95.used, at_95.frees_at), (1, None));
    assert_eq!(party.spots(&mila.key, 55 * MINUTE).used, 0);
}

#[test]
fn a_dropped_track_gives_its_spot_back() {
    let (mila, noor) = (Member::new(), Member::new());
    let ops = [mila.claim(1), noor.add("song"), noor.add("other")];
    assert_eq!(Party::fold(&mila.key, &ops).spots(&noor.key, 1_000).used, 2);

    let mut ops = ops.to_vec();
    ops.push(mila.dropped("song", 1));

    assert_eq!(Party::fold(&mila.key, &ops).spots(&noor.key, 1_000).used, 1);
}

#[test]
fn a_play_remembers_whose_track_it_was_and_its_score() {
    let (mila, noor, ayo) = (Member::new(), Member::new(), Member::new());
    let ops = [
        mila.claim(1),
        noor.add("song"),
        ayo.up("song"),
        noor.up("song"),
        mila.started("song", 1),
    ];

    let party = Party::fold(&mila.key, &ops);

    assert_eq!(party.plays[0].added_by, Some(noor.key));
    assert_eq!(party.plays[0].score, 2);
    assert_eq!(party.votes_cast, 2);
}

#[test]
fn ending_now_is_over_at_once() {
    let mila = Member::new();
    let end = HostAction::End {
        how: Some(Ending::Now),
    };
    let ops = [mila.add("song"), mila.host(0, end)];

    let party = Party::fold(&mila.key, &ops);

    assert!(party.over(0));
    assert!(!party.may_start(0));
}

#[test]
fn an_ending_can_be_called_off() {
    let mila = Member::new();
    let ops = [
        mila.host(
            0,
            HostAction::End {
                how: Some(Ending::Now),
            },
        ),
        mila.host(0, HostAction::End { how: None }),
    ];

    let party = Party::fold(&mila.key, &ops);

    assert_eq!(party.ending, None);
    assert!(!party.over(0));
}

#[test]
fn a_wind_down_plays_the_queue_until_its_time_is_up() {
    let mila = Member::new();
    let end = HostAction::End {
        how: Some(Ending::WindDown { until: 30 * MINUTE }),
    };
    let ops = [mila.add("song"), mila.host(0, end)];
    let party = Party::fold(&mila.key, &ops);

    assert!(party.may_start(29 * MINUTE));
    assert!(!party.over(29 * MINUTE));
    assert!(!party.may_start(30 * MINUTE));
    assert!(party.over(30 * MINUTE));

    let empty = Party::fold(&mila.key, &ops[1..]);
    assert!(empty.over(MINUTE), "nothing left to play");
}

#[test]
fn the_last_track_is_the_next_one_to_start() {
    let mila = Member::new();
    let end = |at: u64| {
        mila.op_at(
            at,
            Action::Host {
                term: 0,
                does: HostAction::End {
                    how: Some(Ending::LastTrack),
                },
            },
        )
    };
    let started = |id: &str, at: u64| {
        mila.op_at(
            at,
            Action::TrackStarted {
                track: track(id),
                term: 1,
                duration_ms: 180_000,
                progress_ms: 0,
            },
        )
    };
    let mut ops = vec![
        mila.claim(1),
        mila.add("one"),
        mila.add("two"),
        mila.add("three"),
        started("one", MINUTE),
        end(2 * MINUTE),
    ];

    let party = Party::fold(&mila.key, &ops);
    assert!(party.may_start(5 * MINUTE));
    assert!(!party.over(5 * MINUTE));

    ops.push(started("two", 5 * MINUTE));
    let party = Party::fold(&mila.key, &ops);
    assert!(!party.may_start(6 * MINUTE));
    assert!(!party.over(6 * MINUTE), "the last track is still playing");
    assert!(party.over(9 * MINUTE));
}

#[test]
fn every_arrival_order_gives_the_same_party_with_hosts_and_people() {
    let (mila, noor, ayo) = (Member::new(), Member::new(), Member::new());
    let added = ayo.add("a");
    let ops = [
        added.clone(),
        mila.host(0, hand_over(&noor)),
        noor.host(1, named("Balcony")),
        noor.host(1, HostAction::RemoveTrack { add: added.id }),
        mila.claim(1),
        ayo.add("b"),
        mila.dropped("b", 1),
        ayo.hello("Ayo"),
    ];
    let expected = Party::fold(&mila.key, &ops);
    assert_eq!(expected.host.member, noor.key);
    assert_eq!(expected.queue, []);

    for shuffled in permutations(&ops) {
        assert_eq!(Party::fold(&mila.key, &shuffled), expected);
    }
}

#[test]
fn every_arrival_order_gives_the_same_party_with_spends_and_duels() {
    let (mila, noor, ayo) = (Member::new(), Member::new(), Member::new());
    let cut = ayo.spend(Purchase::CutTheLine {
        track: track("c"),
        round: 0,
    });
    let duel = mila.duel("a", "b", 1, 1_000);
    let ops = [
        mila.claim(1),
        noor.add("a"),
        noor.add("b"),
        ayo.add("c"),
        cut.clone(),
        mila.settle(&cut, 1, true),
        duel.clone(),
        ayo.pick(&duel, "b"),
        mila.close(&duel, 1, Some("b"), (0, 1)),
    ];
    let expected = Party::fold(&mila.key, &ops);
    assert_eq!(order(&expected), ["c", "b", "a"]);
    assert_eq!(expected.balance(&ayo.key), 10);

    // Nine operations are 362,880 orderings: too many to fold each. Every
    // ordering of the last eight around the claim covers the rules here.
    for mut shuffled in permutations(&ops[1..]) {
        shuffled.push(ops[0].clone());
        assert_eq!(Party::fold(&mila.key, &shuffled), expected);
    }
}

/// Mila plays "song" with "a" and "b" waiting, "a" ahead.
fn a_and_b_wait(mila: &Member, noor: &Member) -> Vec<Op> {
    vec![
        mila.claim(1),
        noor.add("a"),
        noor.add("b"),
        mila.started("song", 1),
    ]
}

#[test]
fn a_lined_up_track_plays_next_whatever_the_votes_say_later() {
    let (mila, noor, ayo) = (Member::new(), Member::new(), Member::new());
    let mut ops = a_and_b_wait(&mila, &noor);
    let lined = mila.lined_up("a", 1);
    ops.extend([lined.clone(), ayo.up("b"), mila.up("b")]);

    let party = Party::fold(&mila.key, &ops);

    assert_eq!(order(&party), ["a", "b"], "b has the higher score");
    assert_eq!((party.queue[0].score, party.queue[1].score), (0, 2));
    assert!(party.queue[0].lined_up && !party.queue[1].lined_up);
    let next = party.lined_up[0].clone();
    assert_eq!((next.id, next.track), (lined.id, track("a")));
    assert_eq!((next.term, next.duration_ms), (1, 180_000));
    assert!(next.stands);
}

/// The tracks the speaker holds, first to last.
fn held(party: &Party) -> Vec<&str> {
    let held = party.lined_up.iter();
    held.map(|next| next.track.0.as_str()).collect()
}

#[test]
fn tracks_play_in_the_order_they_were_lined_up() {
    let (mila, noor, ayo) = (Member::new(), Member::new(), Member::new());
    let mut ops = a_and_b_wait(&mila, &noor);
    ops.extend([noor.add("c"), noor.add("d")]);
    ops.extend(["b", "a", "c"].map(|id| mila.lined_up(id, 1)));
    ops.extend([ayo.up("d"), ayo.up("c")]);

    let party = Party::fold(&mila.key, &ops);

    assert_eq!(held(&party), ["b", "a", "c"]);
    assert_eq!(order(&party), ["b", "a", "c", "d"], "whatever the scores");
    let fixed: Vec<bool> = party.queue.iter().map(|queued| queued.lined_up).collect();
    assert_eq!(fixed, [true, true, true, false]);
}

#[test]
fn a_track_the_speaker_holds_is_not_lined_up_again() {
    let (mila, noor) = (Member::new(), Member::new());
    let mut ops = a_and_b_wait(&mila, &noor);
    let first = mila.lined_up("a", 1);
    ops.extend([first.clone(), mila.lined_up("b", 1), mila.lined_up("a", 1)]);

    let party = Party::fold(&mila.key, &ops);

    assert_eq!(held(&party), ["a", "b"]);
    assert_eq!(party.lined_up[0].id, first.id);
}

#[test]
fn a_line_up_lasts_until_its_track_starts() {
    let (mila, noor) = (Member::new(), Member::new());
    let mut ops = a_and_b_wait(&mila, &noor);
    ops.extend([mila.lined_up("a", 1), mila.started("a", 1)]);

    let party = Party::fold(&mila.key, &ops);

    assert_eq!(party.lined_up, []);
    assert_eq!(order(&party), ["b"]);
    assert!(!party.queue[0].lined_up);

    ops.push(mila.lined_up("b", 1));
    assert_eq!(held(&Party::fold(&mila.key, &ops)), ["b"]);
}

#[test]
fn a_play_takes_off_what_the_speaker_went_through_and_leaves_the_rest() {
    let (mila, noor) = (Member::new(), Member::new());
    let mut ops = a_and_b_wait(&mila, &noor);
    ops.push(noor.add("c"));
    ops.extend(["a", "b", "c"].map(|id| mila.lined_up(id, 1)));
    let after = |play: Op| {
        let ops = [ops.as_slice(), &[play]].concat();
        Party::fold(&mila.key, &ops)
    };

    assert_eq!(held(&after(mila.started("a", 1))), ["b", "c"]);
    assert_eq!(held(&after(mila.started("b", 1))), ["c"]);
    assert_eq!(
        after(mila.started("other", 1)).lined_up,
        [],
        "started by hand at the end of the speaker's queue"
    );
    assert_eq!(
        after(noor.started("a", 1)).lined_up.len(),
        3,
        "noor is not the player"
    );
}

#[test]
fn a_new_player_lines_up_behind_nothing() {
    let (mila, noor) = (Member::new(), Member::new());
    let mut ops = a_and_b_wait(&mila, &noor);
    ops.extend([mila.lined_up("a", 1), noor.claim(2)]);
    ops.extend([noor.started("b", 2), noor.lined_up("a", 2)]);

    let party = Party::fold(&mila.key, &ops);

    assert_eq!(held(&party), ["a"]);
    assert_eq!(party.lined_up[0].term, 2);
}

#[test]
fn the_music_goes_on_until_the_speaker_is_through_all_it_holds() {
    let (mila, noor) = (Member::new(), Member::new());
    let play = mila.op_at(
        MINUTE,
        Action::TrackStarted {
            track: track("song"),
            term: 1,
            duration_ms: 180_000,
            progress_ms: 0,
        },
    );
    let mut ops = vec![mila.claim(1), noor.add("a"), noor.add("b")];
    let until = |ops: &[Op], now| Party::fold(&mila.key, ops).music_until(now);
    assert_eq!(until(&ops, MINUTE), None, "nothing plays");

    ops.push(play.clone());
    assert_eq!(until(&ops, 2 * MINUTE), Some(4 * MINUTE));
    assert_eq!(until(&ops, 4 * MINUTE), None, "it is over");
    let skipped = [ops.as_slice(), &[mila.skip(&play)]].concat();
    assert_eq!(until(&skipped, 2 * MINUTE), None);

    ops.extend([mila.lined_up("a", 1), mila.lined_up("b", 1)]);
    assert_eq!(until(&ops, 2 * MINUTE), Some(10 * MINUTE));
    assert_eq!(
        until(&ops, 9 * MINUTE),
        Some(10 * MINUTE),
        "the player sleeps and wrote nothing down"
    );
    assert_eq!(until(&ops, 10 * MINUTE), None);
    let skipped = [ops.as_slice(), &[mila.skip(&play)]].concat();
    assert_eq!(
        until(&skipped, 2 * MINUTE),
        Some(10 * MINUTE),
        "the player has to be awake to obey a skip"
    );
    let end = HostAction::End {
        how: Some(Ending::Now),
    };
    ops.push(mila.host(0, end));
    assert_eq!(until(&ops, 2 * MINUTE), None);
}

#[test]
fn spots_change_by_the_clock_when_an_add_or_a_bought_spot_is_an_hour_old() {
    let (mila, noor) = (Member::new(), Member::new());
    let add = |id: &str, at: u64| {
        noor.op_at(
            at,
            Action::AddTrack {
                track: track(id),
                round: 0,
                info: crate::testing::info(id),
            },
        )
    };
    let bought = noor.op_at(
        20 * MINUTE,
        Action::Spend {
            buys: Purchase::ExtraSpot,
        },
    );
    let mut ops = vec![
        mila.claim(1),
        add("a", 10 * MINUTE),
        add("b", 30 * MINUTE),
        bought.clone(),
        mila.settle(&bought, 1, true),
    ];
    let party = Party::fold(&mila.key, &ops);

    assert_eq!(party.spots_change_at(&mila.key, 0), None);
    let mut now = 31 * MINUTE;
    let mut seen = Vec::new();
    while let Some(at) = party.spots_change_at(&noor.key, now) {
        assert_eq!(
            party.spots(&noor.key, at - 1),
            party.spots(&noor.key, now),
            "nothing changes before it"
        );
        assert_ne!(party.spots(&noor.key, at), party.spots(&noor.key, at - 1));
        seen.push(at);
        now = at;
    }
    assert_eq!(seen, [70 * MINUTE, 80 * MINUTE, 90 * MINUTE]);

    let no_limit = HostAction::SetRules(Rules {
        spots_per_hour: 0,
        ..Rules::default()
    });
    ops.push(mila.host(0, no_limit));
    let party = Party::fold(&mila.key, &ops);
    assert_eq!(
        party.spots_change_at(&noor.key, 70 * MINUTE),
        Some(90 * MINUTE),
        "a bought spot raises nothing without a limit"
    );
}

#[test]
fn what_the_speaker_holds_is_heard_while_nobody_writes_it_down() {
    let (mila, noor) = (Member::new(), Member::new());
    let mut ops = a_and_b_wait(&mila, &noor);
    ops.extend([noor.add("c"), mila.lined_up("a", 1), mila.lined_up("b", 1)]);
    let party = Party::fold(&mila.key, &ops);
    let ends = party.now_playing().expect("a play").ends_at();
    let length = 180_000_000;
    let at = |now| {
        let waiting = party.still_waiting(now).map(|queued| queued.track.clone());
        let heard = party
            .on_air(now)
            .map(|heard| (heard.track, heard.started_at));
        (heard, waiting.collect::<Vec<_>>())
    };

    let (heard, waiting) = at(ends - 1);
    assert_eq!(heard.expect("music").0, track("song"));
    assert_eq!(waiting, ["a", "b", "c"].map(track));
    assert_eq!(
        at(ends),
        (Some((track("a"), ends)), vec![track("b"), track("c")])
    );
    assert_eq!(
        at(ends + length),
        (Some((track("b"), ends + length)), vec![track("c")])
    );
    assert_eq!(
        at(ends + 2 * length),
        (None, ["a", "b", "c"].map(track).to_vec()),
        "nobody knows that they played: a new player starts them"
    );
}

#[test]
fn nothing_is_lined_up_before_the_first_track_plays() {
    let (mila, noor) = (Member::new(), Member::new());
    let ops = [mila.claim(1), noor.add("a"), mila.lined_up("a", 1)];

    let party = Party::fold(&mila.key, &ops);

    assert_eq!(party.lined_up, [], "there is nothing for it to follow");
}

#[test]
fn only_the_player_lines_a_track_up() {
    let (mila, noor) = (Member::new(), Member::new());
    let mut ops = a_and_b_wait(&mila, &noor);
    ops.push(noor.lined_up("b", 1));
    assert_eq!(
        Party::fold(&mila.key, &ops).lined_up,
        [],
        "noor does not hold term 1"
    );

    ops.extend([mila.lined_up("a", 1), noor.claim(2)]);
    let party = Party::fold(&mila.key, &ops);

    assert_eq!(
        party.lined_up,
        [],
        "a new player has another speaker, with nothing in its queue"
    );
    assert!(!party.queue[0].lined_up);
}

#[test]
fn a_lined_up_track_that_left_the_queue_no_longer_stands() {
    let (mila, noor, ayo) = (Member::new(), Member::new(), Member::new());
    let added = noor.add("a");
    let before = vec![
        mila.claim(1),
        added.clone(),
        ayo.add("b"),
        mila.started("song", 1),
        mila.lined_up("a", 1),
    ];
    let remove = Action::Host {
        term: 0,
        does: HostAction::Remove { member: noor.key },
    };
    let ways_out = [
        noor.take_back(&added),
        mila.host(0, HostAction::RemoveTrack { add: added.id }),
        mila.op_at(1, remove),
        noor.leave(false),
        mila.dropped("a", 1),
    ];

    for out in ways_out {
        let ops = [before.as_slice(), std::slice::from_ref(&out)].concat();
        let party = Party::fold(&mila.key, &ops);

        assert_eq!(order(&party), ["b"], "{:?}", out.action);
        let next = &party.lined_up[0];
        assert_eq!(next.track, track("a"));
        assert!(!next.stands, "{:?}", out.action);
        assert!(!party.queue[0].lined_up);
    }
}

#[test]
fn a_track_the_speaker_started_by_itself_began_before_it_was_written_down() {
    let mila = Member::new();
    let started = mila.op_at(
        100_000_000,
        Action::TrackStarted {
            track: track("a"),
            term: 1,
            duration_ms: 180_000,
            progress_ms: 2_500,
        },
    );

    let party = Party::fold(&mila.key, &[mila.claim(1), mila.add("a"), started]);

    let play = party.now_playing().expect("a track plays");
    assert_eq!(play.started_at, 97_500_000);
    assert_eq!(play.ends_at(), 277_500_000, "when the speaker is through");
}

#[test]
fn a_party_that_winds_down_is_not_over_before_its_lined_up_track() {
    const MINUTE: u64 = 60_000_000;
    let (mila, noor) = (Member::new(), Member::new());
    let started = |id: &str, at: u64| {
        mila.op_at(
            at,
            Action::TrackStarted {
                track: track(id),
                term: 1,
                duration_ms: 180_000,
                progress_ms: 0,
            },
        )
    };
    let wind_down = HostAction::End {
        how: Some(Ending::WindDown { until: 2 * MINUTE }),
    };
    let mut ops = vec![
        mila.claim(1),
        noor.add("a"),
        started("song", 0),
        mila.host(0, wind_down),
    ];
    assert!(Party::fold(&mila.key, &ops).over(3 * MINUTE));

    ops.push(mila.lined_up("a", 1));
    assert!(
        !Party::fold(&mila.key, &ops).over(3 * MINUTE),
        "the speaker moves on to it by itself"
    );

    assert!(
        Party::fold(&mila.key, &ops).over(7 * MINUTE),
        "nobody came back to write it down"
    );

    ops.push(started("a", 3 * MINUTE));
    let party = Party::fold(&mila.key, &ops);
    assert!(!party.over(4 * MINUTE));
    assert!(party.over(6 * MINUTE));
}

#[test]
fn every_arrival_order_gives_the_same_party_with_a_line_up() {
    let (mila, noor, ayo) = (Member::new(), Member::new(), Member::new());
    let cut = ayo.spend(Purchase::CutTheLine {
        track: track("c"),
        round: 0,
    });
    let ops = [
        mila.claim(1),
        noor.add("a"),
        noor.add("b"),
        ayo.add("c"),
        mila.started("song", 1),
        mila.lined_up("b", 1),
        mila.lined_up("a", 1),
        mila.started("b", 1),
        cut.clone(),
        mila.settle(&cut, 1, true),
    ];
    let expected = Party::fold(&mila.key, &ops);
    assert_eq!(
        order(&expected),
        ["a", "c"],
        "the lined-up track, then the one that cut the line"
    );
    assert_eq!(held(&expected), ["a"], "what is left after b");

    // Ten operations are too many orderings to fold each. Every ordering
    // of the last eight around the claim and the first add covers the
    // rules here.
    for mut shuffled in permutations(&ops[2..]) {
        shuffled.extend_from_slice(&ops[..2]);
        assert_eq!(Party::fold(&mila.key, &shuffled), expected);
    }
}
