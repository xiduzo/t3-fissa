use super::*;
use crate::op::{HostAction, Rules};
use crate::party::Pinned;
use crate::testing::{track, Member};

fn order(party: &Party) -> Vec<&str> {
    party
        .queue
        .iter()
        .map(|queued| queued.track.0.as_str())
        .collect()
}

fn every(plays: Option<u32>) -> HostAction {
    HostAction::SetRules(Rules {
        duel_every: plays,
        ..Rules::default()
    })
}

/// A spend for a duel and the player's yes to it.
fn called(player: &Member, buyer: &Member, id: &str) -> [Op; 2] {
    let spend = buyer.spend(Purchase::Duel {
        track: track(id),
        round: 0,
    });
    let yes = player.settle(&spend, 1, true);
    [spend, yes]
}

#[test]
fn a_duel_is_due_after_every_so_many_plays() {
    let (host, ann) = (Member::new(), Member::new());
    let mut ops = vec![
        host.claim(1),
        host.host(0, every(Some(2))),
        ann.add("a"),
        ann.add("b"),
        host.started("one", 1),
    ];
    let party = Party::fold(&host.key, &ops);
    assert_eq!(party.duel_due().map(|due| due.after_tracks), Some(1));
    assert_eq!(party.next_duel(), None);

    ops.push(host.started("two", 1));
    let party = Party::fold(&host.key, &ops);
    assert_eq!(party.duel_due().map(|due| due.after_tracks), Some(0));
    assert_eq!(party.next_duel(), Some((track("a"), track("b"), None)));

    ops.push(host.duel("a", "b", 1, 1_000));
    let party = Party::fold(&host.key, &ops);
    assert_eq!(party.duel_due(), None, "one is running");
    assert_eq!(party.next_duel(), None);
    assert_eq!(party.plays_since_duel, 0);
}

#[test]
fn there_are_no_duels_when_the_rules_switch_them_off_or_the_party_is_ending() {
    let (host, ann) = (Member::new(), Member::new());
    let base = [
        host.claim(1),
        ann.add("a"),
        ann.add("b"),
        host.started("one", 1),
    ];

    let off = [base.as_slice(), &[host.host(0, every(None))]].concat();
    assert_eq!(Party::fold(&host.key, &off).duel_due(), None);
    assert!(Party::fold(&host.key, &base).duel_due().is_some());
    let one_track = [&base[..2], &base[3..]].concat();
    assert_eq!(
        Party::fold(&host.key, &one_track).duel_due(),
        None,
        "one track has nothing to duel"
    );

    let ending = [
        base.as_slice(),
        &[
            host.host(0, every(Some(1))),
            host.host(
                0,
                HostAction::End {
                    how: Some(crate::op::Ending::LastTrack),
                },
            ),
        ],
    ]
    .concat();
    assert_eq!(Party::fold(&host.key, &ending).next_duel(), None);
}

#[test]
fn a_duel_by_the_rules_leaves_out_tracks_that_cut_the_line() {
    let (host, ann) = (Member::new(), Member::new());
    let cut = ann.spend(Purchase::CutTheLine {
        track: track("c"),
        round: 0,
    });
    let ops = [
        host.claim(1),
        host.host(0, every(Some(1))),
        ann.add("a"),
        ann.add("b"),
        ann.add("c"),
        cut.clone(),
        host.settle(&cut, 1, true),
        host.started("one", 1),
    ];

    let party = Party::fold(&host.key, &ops);

    assert_eq!(order(&party), ["c", "a", "b"]);
    assert_eq!(party.next_duel(), Some((track("a"), track("b"), None)));
}

#[test]
fn a_bought_duel_is_between_the_track_and_the_one_after_it() {
    let (host, ann, bo) = (Member::new(), Member::new(), Member::new());
    let mut ops = vec![
        host.claim(1),
        ann.add("a"),
        bo.add("b"),
        ann.add("c"),
        host.started("one", 1),
    ];
    let [spend, yes] = called(&host, &bo, "b");
    ops.extend([spend.clone(), yes]);

    let party = Party::fold(&host.key, &ops);

    assert_eq!(
        party.next_duel(),
        Some((track("b"), track("c"), Some(spend.id)))
    );
    assert_eq!(
        party.duel_due(),
        Some(Due {
            after_tracks: 0,
            called_by: Some(bo.key)
        })
    );
    assert!(party.queue[1].duel_called);

    ops.push(host.op_at(
        9,
        Action::DuelOpened {
            term: 1,
            a: track("b"),
            b: track("c"),
            closes_at: 1_000,
            call: Some(spend.id),
        },
    ));
    let party = Party::fold(&host.key, &ops);
    assert_eq!(party.calls, [], "the player answered the call");
    assert_eq!(party.duels[0].called_by, Some(bo.key));
    assert!(!party.queue[1].duel_called);
}

#[test]
fn a_bought_duel_lapses_when_its_track_leaves_the_queue() {
    let (host, ann, bo) = (Member::new(), Member::new(), Member::new());
    let added = bo.add("b");
    let mut ops = vec![host.claim(1), added.clone(), ann.add("c")];
    ops.extend(called(&host, &bo, "b"));
    assert_eq!(Party::fold(&host.key, &ops).calls.len(), 1);

    ops.push(bo.take_back(&added));

    let party = Party::fold(&host.key, &ops);
    assert_eq!(party.calls, []);
    assert_eq!(party.balance(&bo.key), 25, "nothing is refunded");
}

#[test]
fn a_member_has_one_pick_and_the_latest_counts() {
    let (host, ann, bo) = (Member::new(), Member::new(), Member::new());
    let duel = host.duel("a", "b", 1, 1_000);
    let ops = [
        host.claim(1),
        ann.add("a"),
        ann.add("b"),
        duel.clone(),
        ann.pick(&duel, "a"),
        ann.pick(&duel, "b"),
        bo.pick(&duel, "b"),
        bo.pick(&duel, "neither"),
        host.pick(&duel, "nothing"),
    ];

    let party = Party::fold(&host.key, &ops);
    let duel = party.open_duel().expect("a duel is open");

    assert_eq!(
        duel.votes(),
        (0, 1),
        "bo's latest pick is for no contestant"
    );
    assert_eq!(duel.picks.get(&ann.key), Some(&track("b")));
    assert_eq!(duel.picks.get(&bo.key), None);
}

#[test]
fn the_winner_goes_to_the_front_and_the_loser_keeps_its_place() {
    let (host, ann, bo) = (Member::new(), Member::new(), Member::new());
    let duel = host.duel("b", "c", 1, 1_000);
    let ops = [
        host.claim(1),
        ann.add("a"),
        ann.add("b"),
        ann.add("c"),
        bo.up("a"),
        duel.clone(),
        bo.pick(&duel, "c"),
        host.close(&duel, 1, Some("c"), (0, 1)),
    ];

    let party = Party::fold(&host.key, &ops);

    assert_eq!(order(&party), ["c", "a", "b"]);
    assert_eq!(party.queue[0].pinned, Some(Pinned::DuelWinner));
    assert_eq!(party.balance(&ann.key), 51, "a duel pays nothing");
    let result = party.last_duel().and_then(|duel| duel.result.clone());
    assert_eq!(
        result.map(|result| (result.winner, result.a_votes, result.b_votes)),
        Some((Some(track("c")), 0, 1))
    );
}

#[test]
fn a_track_that_cut_the_line_stays_ahead_of_a_duel_winner() {
    let (host, ann) = (Member::new(), Member::new());
    let cut = ann.spend(Purchase::CutTheLine {
        track: track("a"),
        round: 0,
    });
    let duel = host.duel("b", "c", 1, 1_000);
    let ops = [
        host.claim(1),
        ann.add("a"),
        ann.add("b"),
        ann.add("c"),
        duel.clone(),
        host.close(&duel, 1, Some("c"), (0, 1)),
        cut.clone(),
        host.settle(&cut, 1, true),
    ];

    assert_eq!(order(&Party::fold(&host.key, &ops)), ["a", "c", "b"]);
}

#[test]
fn a_tie_changes_nothing() {
    let (host, ann) = (Member::new(), Member::new());
    let duel = host.duel("a", "b", 1, 1_000);
    let ops = [
        host.claim(1),
        ann.add("a"),
        ann.add("b"),
        duel.clone(),
        host.close(&duel, 1, None, (2, 2)),
    ];

    let party = Party::fold(&host.key, &ops);

    assert_eq!(order(&party), ["a", "b"]);
    assert_eq!(party.queue[0].pinned, None);
    assert_eq!(party.open_duel(), None);
}

#[test]
fn the_first_close_stands_and_a_late_pick_does_not_change_it() {
    let (host, ann, bo) = (Member::new(), Member::new(), Member::new());
    let duel = host.duel("a", "b", 1, 1_000);
    let ops = [
        host.claim(1),
        ann.add("a"),
        ann.add("b"),
        duel.clone(),
        ann.pick(&duel, "b"),
        host.close(&duel, 1, Some("b"), (0, 1)),
        host.close(&duel, 1, Some("a"), (5, 0)),
        bo.close(&duel, 1, Some("a"), (9, 0)),
        bo.pick(&duel, "a"),
        host.pick(&duel, "a"),
    ];

    let party = Party::fold(&host.key, &ops);

    let result = party.duels[0].result.as_ref().expect("the duel is closed");
    assert_eq!(result.winner, Some(track("b")));
    assert_eq!((result.a_votes, result.b_votes), (0, 1));
    assert_eq!(order(&party), ["b", "a"]);
    assert_eq!(
        party.duels[0].votes(),
        (2, 1),
        "the late picks are still shown"
    );
}

#[test]
fn only_the_player_opens_and_closes_a_duel() {
    let (host, ann) = (Member::new(), Member::new());
    let duel = host.duel("a", "b", 1, 1_000);
    let fake = ann.duel("b", "a", 1, 1_000);
    let ops = [
        host.claim(1),
        ann.add("a"),
        ann.add("b"),
        fake.clone(),
        ann.close(&fake, 1, Some("b"), (0, 9)),
        duel.clone(),
        ann.close(&duel, 1, Some("b"), (0, 9)),
    ];

    let party = Party::fold(&host.key, &ops);

    assert_eq!(party.duels.len(), 1);
    assert_eq!(party.duels[0].result, None);
    assert_eq!(order(&party), ["a", "b"]);
}

#[test]
fn a_close_names_a_duel_the_player_opened_before_it() {
    let (host, ann) = (Member::new(), Member::new());
    let never_opened = ann.duel("a", "b", 1, 1_000);
    let ops = [
        host.claim(1),
        ann.add("a"),
        ann.add("b"),
        host.close(&never_opened, 1, Some("b"), (0, 1)),
        host.duel("a", "a", 1, 1_000),
    ];

    let party = Party::fold(&host.key, &ops);

    assert_eq!(party.duels, [], "a track does not duel itself");
    assert_eq!(order(&party), ["a", "b"]);
}

#[test]
fn a_winner_that_played_meanwhile_wins_nothing_for_its_next_round() {
    let (host, ann) = (Member::new(), Member::new());
    let duel = host.duel("a", "b", 1, 1_000);
    let ops = [
        host.claim(1),
        ann.add("a"),
        ann.add("b"),
        ann.add("c"),
        duel.clone(),
        host.started("b", 1),
        host.close(&duel, 1, Some("b"), (0, 1)),
        host.started("other", 1),
        ann.add_for("b", 1),
    ];

    let party = Party::fold(&host.key, &ops);

    assert_eq!(order(&party), ["a", "c", "b"]);
}

#[test]
fn a_removed_members_pick_is_not_heard() {
    let (host, ann, troll) = (Member::new(), Member::new(), Member::new());
    let duel = host.duel("a", "b", 1, 1_000);
    let ops = [
        host.claim(1),
        ann.add("a"),
        ann.add("b"),
        duel.clone(),
        troll.pick(&duel, "b"),
        host.host(0, HostAction::Remove { member: troll.key }),
    ];

    let party = Party::fold(&host.key, &ops);

    assert_eq!(party.duels[0].votes(), (0, 0));
}

#[test]
fn a_streak_counts_winners_picked_in_a_row() {
    let (host, ann, bo) = (Member::new(), Member::new(), Member::new());
    let mut ops = vec![host.claim(1), ann.add("a"), ann.add("b")];
    // Bo picks the loser first, then the winner twice, sits one out, and
    // one duel is a tie.
    let rounds: [(Option<&str>, Option<&str>); 5] = [
        (Some("a"), Some("b")),
        (Some("b"), Some("b")),
        (None, Some("b")),
        (Some("a"), None),
        (Some("b"), Some("b")),
    ];
    for (pick, winner) in rounds {
        let duel = host.duel("a", "b", 1, 1_000);
        ops.push(duel.clone());
        ops.extend(pick.map(|pick| bo.pick(&duel, pick)));
        ops.push(ann.pick(&duel, "a"));
        ops.push(host.close(&duel, 1, winner, (0, 0)));
    }

    let party = Party::fold(&host.key, &ops);

    assert_eq!(party.streak(&bo.key), 2);
    assert_eq!(party.streak(&ann.key), 0);
    assert_eq!(party.streak(&host.key), 0, "never picked");
}

#[test]
fn a_lined_up_track_is_not_put_up_for_a_duel() {
    let (host, ann) = (Member::new(), Member::new());
    let mut ops = vec![
        host.claim(1),
        host.host(0, every(Some(1))),
        ann.add("a"),
        ann.add("b"),
        ann.add("c"),
        host.started("one", 1),
        host.lined_up("a", 1),
    ];
    let party = Party::fold(&host.key, &ops);

    assert_eq!(
        party.next_duel(),
        Some((track("b"), track("c"), None)),
        "a plays next whoever wins"
    );

    ops.extend(called(&host, &ann, "a"));
    let party = Party::fold(&host.key, &ops);
    assert_eq!(
        party.next_duel(),
        Some((track("b"), track("c"), None)),
        "a duel bought for it does not open either"
    );
}
