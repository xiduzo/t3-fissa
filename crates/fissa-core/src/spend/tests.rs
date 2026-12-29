use super::*;
use crate::op::{HostAction, Rules};
use crate::testing::{track, Member};

const MINUTE: u64 = 60_000_000;

fn order(party: &Party) -> Vec<&str> {
    party
        .queue
        .iter()
        .map(|queued| queued.track.0.as_str())
        .collect()
}

/// A spend and the player's yes to it.
fn bought(player: &Member, buyer: &Member, buys: Purchase) -> [Op; 2] {
    let spend = buyer.spend(buys);
    let yes = player.settle(&spend, 1, true);
    [spend, yes]
}

fn boost(id: &str) -> Purchase {
    Purchase::Boost {
        track: track(id),
        round: 0,
    }
}

fn cut(id: &str) -> Purchase {
    Purchase::CutTheLine {
        track: track(id),
        round: 0,
    }
}

fn shield(id: &str) -> Purchase {
    Purchase::Shield {
        track: track(id),
        round: 0,
    }
}

fn duel(id: &str) -> Purchase {
    Purchase::Duel {
        track: track(id),
        round: 0,
    }
}

fn rules(rules: Rules) -> HostAction {
    HostAction::SetRules(rules)
}

#[test]
fn a_boost_lifts_a_track_and_pays_its_owner_nothing() {
    let (host, ann, bo) = (Member::new(), Member::new(), Member::new());
    let mut ops = vec![host.claim(1), ann.add("a"), bo.add("b")];
    assert_eq!(order(&Party::fold(&host.key, &ops)), ["a", "b"]);

    ops.extend(bought(&host, &bo, boost("b")));
    let party = Party::fold(&host.key, &ops);

    assert_eq!(order(&party), ["b", "a"]);
    assert_eq!((party.queue[0].score, party.queue[0].boost), (BOOST, BOOST));
    assert_eq!(party.balance(&bo.key), 40);

    ops.push(host.started("b", 1));
    let party = Party::fold(&host.key, &ops);
    assert_eq!(party.balance(&bo.key), 40, "a boost is not a vote");
    assert_eq!(party.plays[0].score, 0);
}

#[test]
fn a_second_boost_adds_to_the_first() {
    let (host, bo) = (Member::new(), Member::new());
    let mut ops = vec![host.claim(1), bo.add("b")];
    ops.extend(bought(&host, &bo, boost("b")));
    ops.extend(bought(&host, &bo, boost("b")));

    let party = Party::fold(&host.key, &ops);

    assert_eq!(party.queue[0].boost, 2 * BOOST);
    assert_eq!(party.balance(&bo.key), 30);
}

#[test]
fn tracks_that_cut_the_line_play_first_in_the_order_they_cut() {
    let (host, ann, bo, cy) = (Member::new(), Member::new(), Member::new(), Member::new());
    let mut ops = vec![
        host.claim(1),
        ann.add("a"),
        bo.add("b"),
        cy.add("c"),
        bo.up("a"),
    ];
    ops.extend(bought(&host, &cy, cut("c")));
    ops.extend(bought(&host, &bo, cut("b")));

    let party = Party::fold(&host.key, &ops);

    assert_eq!(order(&party), ["c", "b", "a"]);
    assert_eq!(
        party.queue[0].pinned,
        Some(crate::party::Pinned::CutTheLine)
    );
    assert_eq!(party.queue[2].pinned, None);
    assert_eq!(party.balance(&cy.key), 10);
}

#[test]
fn a_purchase_for_an_earlier_round_does_nothing_to_the_track_now() {
    let (host, ann, bo) = (Member::new(), Member::new(), Member::new());
    let mut ops = vec![host.claim(1), bo.add("b")];
    ops.extend(bought(&host, &bo, cut("b")));
    ops.extend(bought(&host, &bo, boost("b")));
    ops.extend([
        host.started("b", 1),
        host.started("other", 1),
        ann.add("a"),
        bo.add_for("b", 1),
    ]);

    let party = Party::fold(&host.key, &ops);

    assert_eq!(order(&party), ["a", "b"]);
    assert_eq!((party.queue[1].boost, party.queue[1].pinned), (0, None));
}

#[test]
fn an_extra_spot_raises_the_limit_for_an_hour() {
    let (host, bo) = (Member::new(), Member::new());
    let spend = bo.op_at(
        20 * MINUTE,
        Action::Spend {
            buys: Purchase::ExtraSpot,
        },
    );
    let ops = [
        host.claim(1),
        host.host(
            0,
            rules(Rules {
                spots_per_hour: 1,
                ..Rules::default()
            }),
        ),
        spend.clone(),
        host.settle(&spend, 1, true),
    ];

    let party = Party::fold(&host.key, &ops);

    assert_eq!(party.spots(&bo.key, 30 * MINUTE).limit, 2);
    assert_eq!(party.spots(&bo.key, 81 * MINUTE).limit, 1);
    assert_eq!(party.spots(&host.key, 30 * MINUTE).limit, 1);
}

#[test]
fn a_shield_lasts_from_the_players_answer() {
    let (host, bo) = (Member::new(), Member::new());
    let spend = bo.spend(shield("b"));
    let yes = host.op_at(
        5 * MINUTE,
        Action::SpendSettled {
            spend: spend.id,
            term: 1,
            accepted: true,
        },
    );
    let ops = [host.claim(1), bo.add("b"), spend, yes];

    let party = Party::fold(&host.key, &ops);

    assert_eq!(party.queue[0].shielded_until, Some(5 * MINUTE + SHIELD_FOR));
}

#[test]
fn a_member_buys_only_for_their_own_waiting_track() {
    let (host, ann, bo) = (Member::new(), Member::new(), Member::new());
    let ops = [host.claim(1), ann.add("a"), host.started("played", 1)];
    let party = Party::fold(&host.key, &ops);

    assert_eq!(party.may_buy(&ann.key, &boost("a"), 0), Ok(()));
    assert_eq!(
        party.may_buy(&bo.key, &boost("a"), 0),
        Err(Refusal::NotYours)
    );
    assert_eq!(
        party.may_buy(&ann.key, &boost("gone"), 0),
        Err(Refusal::NotWaiting)
    );
    let another_round = Purchase::Boost {
        track: track("a"),
        round: 1,
    };
    assert_eq!(
        party.may_buy(&ann.key, &another_round, 0),
        Err(Refusal::NotWaiting)
    );
}

#[test]
fn points_have_to_be_there() {
    let (host, bo) = (Member::new(), Member::new());
    let mut ops = vec![host.claim(1), bo.add("b")];
    ops.extend(bought(&host, &bo, cut("b")));
    let party = Party::fold(&host.key, &ops);
    assert_eq!(party.may_buy(&bo.key, &boost("b"), 0), Ok(()));

    ops.extend(bought(&host, &bo, boost("b")));
    let party = Party::fold(&host.key, &ops);

    assert_eq!(party.balance(&bo.key), 0);
    assert_eq!(
        party.may_buy(&bo.key, &boost("b"), 0),
        Err(Refusal::NotEnoughPoints)
    );
}

#[test]
fn a_member_cuts_the_line_once_an_hour() {
    let (host, ann, bo) = (Member::new(), Member::new(), Member::new());
    let spend = bo.spend(cut("b"));
    let yes = host.op_at(
        10 * MINUTE,
        Action::SpendSettled {
            spend: spend.id,
            term: 1,
            accepted: true,
        },
    );
    let ops = [
        host.claim(1),
        bo.add("b"),
        bo.add("c"),
        ann.add("a"),
        spend,
        yes,
    ];
    let party = Party::fold(&host.key, &ops);

    assert_eq!(
        party.may_buy(&bo.key, &cut("c"), 40 * MINUTE),
        Err(Refusal::CutUsed {
            again_at: 70 * MINUTE
        })
    );
    assert_eq!(
        party.may_buy(&bo.key, &cut("c"), 70 * MINUTE),
        Err(Refusal::NotEnoughPoints),
        "the hour is over, the points are not back"
    );
    assert_eq!(party.may_buy(&ann.key, &cut("a"), 40 * MINUTE), Ok(()));
}

#[test]
fn a_shield_is_for_the_three_members_with_the_most_points() {
    let host = Member::new();
    let ahead = [Member::new(), Member::new(), Member::new()];
    let behind = Member::new();
    let mut ops = vec![host.claim(1), behind.hello("Dee"), behind.add("mine")];
    for (number, member) in ahead.iter().enumerate() {
        let id = format!("track-{number}");
        ops.extend([member.hello("Ahead"), member.add(&id), behind.up(&id)]);
    }
    let party = Party::fold(&host.key, &ops);

    assert_eq!(
        party.may_buy(&behind.key, &shield("mine"), 0),
        Err(Refusal::NotTopThree)
    );
    assert_eq!(party.may_buy(&ahead[0].key, &shield("track-0"), 0), Ok(()));
}

#[test]
fn an_extra_spot_needs_a_limit_to_raise() {
    let host = Member::new();
    let no_limit = rules(Rules {
        spots_per_hour: 0,
        ..Rules::default()
    });

    let party = Party::fold(&host.key, &[host.host(0, no_limit)]);

    assert_eq!(
        party.may_buy(&host.key, &Purchase::ExtraSpot, 0),
        Err(Refusal::NoSpotLimit)
    );
    assert_eq!(
        Party::fold(&host.key, &[]).may_buy(&host.key, &Purchase::ExtraSpot, 0),
        Ok(())
    );
}

#[test]
fn a_duel_is_bought_for_a_track_with_one_after_it_and_only_once() {
    let (host, ann, bo) = (Member::new(), Member::new(), Member::new());
    let mut ops = vec![
        host.claim(1),
        ann.add("a"),
        bo.add("b"),
        host.started("playing", 1),
    ];
    let party = Party::fold(&host.key, &ops);
    assert_eq!(party.may_buy(&ann.key, &duel("a"), 0), Ok(()));
    let ends = party.plays[0].ends_at();
    assert_eq!(
        party.may_buy(&ann.key, &duel("a"), ends - DUEL_WINDOW),
        Err(Refusal::TooLate)
    );
    assert_eq!(
        party.may_buy(&bo.key, &duel("b"), 0),
        Err(Refusal::NothingAfter)
    );

    ops.extend(bought(&host, &ann, duel("a")));
    let party = Party::fold(&host.key, &ops);
    assert!(party.queue[0].duel_called);
    assert_eq!(
        party.may_buy(&ann.key, &duel("a"), 0),
        Err(Refusal::AlreadyCalled)
    );
}

#[test]
fn a_duel_cannot_be_bought_when_the_rules_switch_duels_off() {
    let (host, ann, bo) = (Member::new(), Member::new(), Member::new());
    let off = rules(Rules {
        duel_every: None,
        ..Rules::default()
    });
    let ops = [
        host.claim(1),
        host.host(0, off),
        ann.add("a"),
        bo.add("b"),
        host.started("playing", 1),
    ];

    let party = Party::fold(&host.key, &ops);

    assert_eq!(
        party.may_buy(&ann.key, &duel("a"), 0),
        Err(Refusal::DuelsOff)
    );
}

#[test]
fn a_spend_waits_for_the_player_and_shows_what_it_asks_for() {
    let (host, bo) = (Member::new(), Member::new());
    let spend = bo.spend(boost("b"));
    let ops = [host.claim(1), bo.add("b"), spend.clone()];

    let party = Party::fold(&host.key, &ops);

    assert_eq!(party.unsettled.len(), 1);
    assert_eq!(party.unsettled[0].buys, boost("b"));
    assert_eq!(party.spent, []);
    assert_eq!(party.queue[0].boost, 0);
}

#[test]
fn nothing_is_bought_for_a_track_that_is_lined_up() {
    let (host, ann, bo) = (Member::new(), Member::new(), Member::new());
    let ops = [
        host.claim(1),
        ann.add("a"),
        ann.add("b"),
        bo.add("c"),
        host.started("song", 1),
        host.lined_up("a", 1),
    ];
    let party = Party::fold(&host.key, &ops);

    for buys in [boost("a"), cut("a"), shield("a"), duel("a")] {
        assert_eq!(
            party.may_buy(&ann.key, &buys, 0),
            Err(Refusal::LinedUp),
            "{buys:?}: it plays next as it is"
        );
    }
    assert_eq!(party.may_buy(&ann.key, &boost("b"), 0), Ok(()));
    assert_eq!(Refusal::LinedUp.code(), "lined-up");
}

#[test]
fn a_track_that_cuts_the_line_goes_behind_the_one_that_is_lined_up() {
    let (host, ann, bo) = (Member::new(), Member::new(), Member::new());
    let mut ops = vec![
        host.claim(1),
        ann.add("a"),
        ann.add("b"),
        bo.add("c"),
        host.started("song", 1),
        host.lined_up("a", 1),
    ];
    ops.extend(bought(&host, &bo, cut("c")));

    let party = Party::fold(&host.key, &ops);

    assert_eq!(order(&party), ["a", "c", "b"]);
}
