//! What a device should do next for playback.
//!
//! [`step`] looks at the party and the clock and names one thing to do. The
//! node does it, the party changes, and the node asks again. Keeping the
//! decision here, with no Spotify and no network, is what lets every case be
//! tested.

use std::cmp::Ordering;

use p2panda_core::{Hash, VerifyingKey};

use crate::duel::{DUEL_LEAD, DUEL_MARGIN, DUEL_WINDOW};
use crate::op::{Ending, TrackId};
use crate::party::Party;

/// How long past the end of the last track a player may stay quiet before
/// another member takes over, in microseconds.
///
/// The end is counted on the player's clock and "now" on the taker's, so this
/// has to be well above the difference between two phones' clocks.
pub const TAKEOVER_AFTER: u64 = 15_000_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    /// Claim this term: nobody is the player, or the player has gone quiet.
    Claim { term: u64 },
    /// Start this track on Spotify, then record it as started.
    Start { track: TrackId, term: u64 },
    /// Record this waiting track as dropped: the party voted it down.
    Drop { track: TrackId, term: u64 },
    /// Open a duel between these two waiting tracks, `a` the one ahead.
    OpenDuel {
        term: u64,
        a: TrackId,
        b: TrackId,
        closes_at: u64,
        call: Option<Hash>,
    },
    /// Close this duel with the picks counted now.
    CloseDuel {
        term: u64,
        duel: Hash,
        winner: Option<TrackId>,
        a_votes: u32,
        b_votes: u32,
    },
    /// Silence the speaker: the host skipped with nothing to play next, or
    /// ended the party. Then nothing to do until this time, in microseconds,
    /// or until the party changes.
    Stop { until: u64 },
    /// Answer this spend.
    Settle {
        spend: Hash,
        term: u64,
        accepted: bool,
    },
    /// Nothing to do until this time, in microseconds, or until the party
    /// changes. `None` means only a change can bring work.
    Wait { until: Option<u64> },
}

/// The next thing `me` should do.
///
/// `can_play` says whether this device may become the player: it is signed in
/// to a Spotify Premium account and its owner allows it.
#[must_use]
pub fn step(party: &Party, me: &VerifyingKey, can_play: bool, now: u64) -> Step {
    let next = party.queue.first();
    let ends = party.now_playing().map(crate::party::Play::ends_at);
    let may_start = party.may_start(now);

    match &party.player {
        Some(player) if player.member == *me => as_player(party, player.term, now),
        // With nothing to play there is nothing to take over for.
        _ if !can_play || next.is_none() || !may_start => Step::Wait { until: None },
        None => Step::Claim { term: 1 },
        Some(player) => {
            let quiet_since = ends.unwrap_or_default().max(player.claimed_at);
            let take_over_at = quiet_since.saturating_add(TAKEOVER_AFTER);
            if now >= take_over_at {
                Step::Claim {
                    term: player.term.saturating_add(1),
                }
            } else {
                Step::Wait {
                    until: Some(take_over_at),
                }
            }
        }
    }
}

/// The next thing the player should do: first what others wait for (a duel
/// to close, a spend to answer, a track to drop), then the music.
fn as_player(party: &Party, term: u64, now: u64) -> Step {
    if let Some(step) = bookkeeping(party, term, now) {
        return step;
    }
    let open = party.open_duel();
    let next = party.queue.first();
    let ends = party.now_playing().map(crate::party::Play::ends_at);
    let stopped = stopped(party);

    if let Some(until) = ends.filter(|until| now < *until && !stopped) {
        let left = until - now;
        let mut wake = until;
        if let Some((a, b, call)) = party.next_duel() {
            if left > DUEL_LEAD {
                wake = until - DUEL_LEAD;
            } else if left >= DUEL_WINDOW + DUEL_MARGIN {
                return Step::OpenDuel {
                    term,
                    a,
                    b,
                    closes_at: now.saturating_add(DUEL_WINDOW),
                    call,
                };
            }
        }
        if let Some(duel) = open {
            wake = wake.min(duel.closes_at);
        }
        return Step::Wait { until: Some(wake) };
    }
    // The duel says what plays next, so the next track waits for it.
    if let Some(duel) = open {
        return Step::Wait {
            until: Some(duel.closes_at),
        };
    }
    match (ends, next) {
        (_, Some(queued)) if party.may_start(now) => Step::Start {
            track: queued.track.clone(),
            term,
        },
        (Some(until), _) if now < until => Step::Stop { until },
        _ => Step::Wait { until: None },
    }
}

/// Whether the host cut the music short: a skip of what plays, or an end
/// to the party at once.
fn stopped(party: &Party) -> bool {
    party.now_playing().is_some_and(|play| play.skipped)
        || matches!(party.ending, Some(closing) if closing.how == Ending::Now)
}

/// A duel to close, a spend to answer or a track to drop, if there is one.
///
/// A duel closes when its time is up. It closes at once when the host cut
/// the music short, because a skip does not wait for a vote, and when an
/// earlier player opened it, because its end is on that player's clock.
fn bookkeeping(party: &Party, term: u64, now: u64) -> Option<Step> {
    let waits = |track: &TrackId| party.queue.iter().any(|queued| queued.track == *track);
    let cut_short = stopped(party);
    let over = party.duels.iter().find(|duel| {
        duel.result.is_none() && (cut_short || duel.term < term || now >= duel.closes_at)
    });
    if let Some(duel) = over {
        let (a_votes, b_votes) = duel.votes();
        let ahead = match a_votes.cmp(&b_votes) {
            Ordering::Greater => Some(&duel.a),
            Ordering::Less => Some(&duel.b),
            Ordering::Equal => None,
        };
        return Some(Step::CloseDuel {
            term,
            duel: duel.id,
            winner: ahead.filter(|_| waits(&duel.a) && waits(&duel.b)).cloned(),
            a_votes,
            b_votes,
        });
    }
    if let Some(spend) = party.unsettled.first() {
        return Some(Step::Settle {
            spend: spend.id,
            term,
            accepted: party.may_buy(&spend.by, &spend.buys, now).is_ok(),
        });
    }
    let skip_at = i64::from(party.rules.skip_at);
    let open = party.open_duel();
    let protected = |queued: &crate::party::Queued| {
        queued.shielded_until.is_some_and(|until| now < until)
            || open.is_some_and(|duel| duel.a == queued.track || duel.b == queued.track)
    };
    party
        .queue
        .iter()
        .find(|queued| skip_at < 0 && queued.score <= skip_at && !protected(queued))
        .map(|out| Step::Drop {
            track: out.track.clone(),
            term,
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::op::{Action, Op};
    use crate::testing::{track, Member};

    const SECOND: u64 = 1_000_000;

    /// A three-minute track started at a chosen time.
    fn started_at(player: &Member, id: &str, at: u64) -> Op {
        player.op_at(
            at,
            Action::TrackStarted {
                track: track(id),
                term: 1,
                duration_ms: 180_000,
            },
        )
    }

    fn claimed_at(player: &Member, at: u64) -> Op {
        player.op_at(at, Action::ClaimPlayer { term: 1 })
    }

    fn party(owner: &Member, ops: &[Op]) -> Party {
        Party::fold(&owner.key, ops)
    }

    #[test]
    fn nobody_claims_while_there_is_nothing_to_play() {
        let me = Member::new();

        let step = step(&party(&me, &[]), &me.key, true, 0);

        assert_eq!(step, Step::Wait { until: None });
    }

    #[test]
    fn the_first_member_who_can_play_claims_the_first_term() {
        let (me, guest) = (Member::new(), Member::new());
        let party = party(&me, &[guest.add("song")]);

        assert_eq!(step(&party, &me.key, true, 0), Step::Claim { term: 1 });
        assert_eq!(
            step(&party, &guest.key, false, 0),
            Step::Wait { until: None },
            "a member without Premium never claims"
        );
    }

    #[test]
    fn the_player_starts_the_head_of_the_queue() {
        let me = Member::new();
        let party = party(&me, &[me.add("song"), me.claim(1)]);

        assert_eq!(
            step(&party, &me.key, true, 0),
            Step::Start {
                track: track("song"),
                term: 1
            }
        );
    }

    #[test]
    fn the_player_waits_for_the_track_to_end_then_starts_the_next() {
        let me = Member::new();
        let ops = [
            me.add("song"),
            me.add("next"),
            me.claim(1),
            started_at(&me, "song", 10 * SECOND),
        ];
        let party = party(&me, &ops);
        let end = 190 * SECOND;

        assert_eq!(
            step(&party, &me.key, true, 60 * SECOND),
            Step::Wait { until: Some(end) }
        );
        assert_eq!(
            step(&party, &me.key, true, end),
            Step::Start {
                track: track("next"),
                term: 1
            }
        );
    }

    #[test]
    fn the_player_waits_for_a_track_when_the_queue_is_empty() {
        let me = Member::new();
        let ops = [me.add("song"), me.claim(1), started_at(&me, "song", 0)];

        let step = step(&party(&me, &ops), &me.key, true, 500 * SECOND);

        assert_eq!(step, Step::Wait { until: None });
    }

    #[test]
    fn a_skip_starts_the_next_track_at_once() {
        let me = Member::new();
        let play = started_at(&me, "song", 10 * SECOND);
        let ops = [
            me.add("song"),
            me.add("next"),
            me.claim(1),
            play.clone(),
            me.skip(&play),
        ];

        let step = step(&party(&me, &ops), &me.key, true, 20 * SECOND);

        assert_eq!(
            step,
            Step::Start {
                track: track("next"),
                term: 1
            }
        );
    }

    #[test]
    fn the_player_answers_a_spend_before_anything_else() {
        use crate::op::Purchase;
        let (me, guest) = (Member::new(), Member::new());
        let cut = || Purchase::CutTheLine {
            track: track("theirs"),
            round: 0,
        };
        let covered = guest.spend(cut());
        let ops = [
            me.add("song"),
            guest.add("theirs"),
            me.claim(1),
            covered.clone(),
        ];

        assert_eq!(
            step(&party(&me, &ops), &me.key, true, 0),
            Step::Settle {
                spend: covered.id,
                term: 1,
                accepted: true
            }
        );

        let too_much = guest.spend(Purchase::Shield {
            track: track("theirs"),
            round: 0,
        });
        let ops = [
            ops.as_slice(),
            &[me.settle(&covered, 1, true), too_much.clone()],
        ]
        .concat();

        assert_eq!(
            step(&party(&me, &ops), &me.key, true, 0),
            Step::Settle {
                spend: too_much.id,
                term: 1,
                accepted: false
            },
            "the first spend left ten points"
        );
    }

    #[test]
    fn another_member_takes_over_once_the_player_has_gone_quiet() {
        let (gone, me) = (Member::new(), Member::new());
        let ops = [
            gone.add("song"),
            me.add("next"),
            claimed_at(&gone, 0),
            started_at(&gone, "song", 10 * SECOND),
        ];
        let party = party(&gone, &ops);
        let take_over_at = 190 * SECOND + TAKEOVER_AFTER;

        assert_eq!(
            step(&party, &me.key, true, 100 * SECOND),
            Step::Wait {
                until: Some(take_over_at)
            }
        );
        assert_eq!(
            step(&party, &me.key, true, take_over_at),
            Step::Claim { term: 2 }
        );
    }

    #[test]
    fn a_new_player_gets_time_to_start_before_anyone_takes_over() {
        let (new, me) = (Member::new(), Member::new());
        let ops = [me.add("song"), claimed_at(&new, 100 * SECOND)];
        let party = party(&new, &ops);

        assert_eq!(
            step(&party, &me.key, true, 101 * SECOND),
            Step::Wait {
                until: Some(100 * SECOND + TAKEOVER_AFTER)
            }
        );
    }

    #[test]
    fn the_player_drops_a_track_the_party_voted_down() {
        let (me, ann, bo, cy) = (Member::new(), Member::new(), Member::new(), Member::new());
        let down = |member: &Member| member.vote("song", 0, crate::op::Vote::Down);
        let mut ops = vec![claimed_at(&me, 0), ann.add("song"), down(&bo), down(&cy)];
        assert_eq!(
            step(&party(&me, &ops), &me.key, true, 0),
            Step::Start {
                track: track("song"),
                term: 1
            },
            "two down is not three"
        );

        ops.push(down(&me));

        assert_eq!(
            step(&party(&me, &ops), &me.key, true, 0),
            Step::Drop {
                track: track("song"),
                term: 1
            }
        );
        assert_eq!(
            step(&party(&me, &ops), &ann.key, true, 0),
            Step::Wait {
                until: Some(TAKEOVER_AFTER)
            },
            "only the player drops"
        );
    }

    #[test]
    fn the_player_stops_the_music_when_the_host_ends_the_party() {
        use crate::op::HostAction;
        let me = Member::new();
        let end = me.host(
            0,
            HostAction::End {
                how: Some(Ending::Now),
            },
        );
        let ops = [
            claimed_at(&me, 0),
            started_at(&me, "song", SECOND),
            me.add("next"),
            end,
        ];

        let party = party(&me, &ops);

        assert_eq!(
            step(&party, &me.key, true, 10 * SECOND),
            Step::Stop {
                until: 181 * SECOND
            }
        );
        assert_eq!(
            step(&party, &me.key, true, 200 * SECOND),
            Step::Wait { until: None },
            "nothing is playing any more"
        );
    }

    #[test]
    fn a_skip_with_nothing_next_stops_the_music() {
        let me = Member::new();
        let play = started_at(&me, "song", SECOND);
        let ops = [claimed_at(&me, 0), play.clone(), me.skip(&play)];

        assert_eq!(
            step(&party(&me, &ops), &me.key, true, 10 * SECOND),
            Step::Stop {
                until: 181 * SECOND
            }
        );
    }

    #[test]
    fn nobody_takes_over_a_party_that_may_not_start_a_track() {
        use crate::op::HostAction;
        let (host, me) = (Member::new(), Member::new());
        let end = host.host(
            0,
            HostAction::End {
                how: Some(Ending::Now),
            },
        );
        let ops = [claimed_at(&host, 0), host.add("song"), end];

        assert_eq!(
            step(&party(&host, &ops), &me.key, true, 60 * SECOND),
            Step::Wait { until: None }
        );
    }

    /// A party where `me` plays "song" from second 1, with these tracks
    /// waiting and a duel due.
    fn with_a_duel_due(me: &Member, guest: &Member, waiting: &[&str]) -> Vec<Op> {
        use crate::op::{HostAction, Rules};
        let rules = HostAction::SetRules(Rules {
            duel_every: Some(1),
            ..Rules::default()
        });
        let mut ops = vec![claimed_at(me, 0), me.host(0, rules)];
        ops.extend(waiting.iter().map(|id| guest.add(id)));
        ops.push(started_at(me, "song", SECOND));
        ops
    }

    #[test]
    fn the_player_opens_a_duel_that_is_due_near_the_end_of_the_track() {
        let (me, guest) = (Member::new(), Member::new());
        let ops = with_a_duel_due(&me, &guest, &["a", "b"]);
        let party = party(&me, &ops);
        let ends = 181 * SECOND;

        assert_eq!(
            step(&party, &me.key, true, 60 * SECOND),
            Step::Wait {
                until: Some(ends - DUEL_LEAD)
            },
            "too early"
        );
        assert_eq!(
            step(&party, &me.key, true, ends - 20 * SECOND),
            Step::OpenDuel {
                term: 1,
                a: track("a"),
                b: track("b"),
                closes_at: ends - 10 * SECOND,
                call: None,
            }
        );
        assert_eq!(
            step(&party, &me.key, true, ends - 5 * SECOND),
            Step::Wait { until: Some(ends) },
            "too late to decide it before the next track"
        );
    }

    #[test]
    fn a_duel_needs_two_tracks() {
        let (me, guest) = (Member::new(), Member::new());
        let ops = with_a_duel_due(&me, &guest, &["a"]);

        assert_eq!(
            step(&party(&me, &ops), &me.key, true, 170 * SECOND),
            Step::Wait {
                until: Some(181 * SECOND)
            }
        );
    }

    #[test]
    fn the_player_closes_a_duel_with_the_picks_it_has() {
        let (me, guest, other) = (Member::new(), Member::new(), Member::new());
        let mut ops = with_a_duel_due(&me, &guest, &["a", "b"]);
        let duel = me.duel("a", "b", 1, 170 * SECOND);
        ops.extend([duel.clone(), guest.pick(&duel, "b")]);

        assert_eq!(
            step(&party(&me, &ops), &me.key, true, 165 * SECOND),
            Step::Wait {
                until: Some(170 * SECOND)
            },
            "still taking votes"
        );
        assert_eq!(
            step(&party(&me, &ops), &me.key, true, 170 * SECOND),
            Step::CloseDuel {
                term: 1,
                duel: duel.id,
                winner: Some(track("b")),
                a_votes: 0,
                b_votes: 1,
            }
        );

        ops.push(other.pick(&duel, "a"));
        assert_eq!(
            step(&party(&me, &ops), &me.key, true, 170 * SECOND),
            Step::CloseDuel {
                term: 1,
                duel: duel.id,
                winner: None,
                a_votes: 1,
                b_votes: 1,
            },
            "a tie has no winner"
        );
    }

    #[test]
    fn a_duel_has_no_winner_when_one_of_its_tracks_left_the_queue() {
        let (me, guest) = (Member::new(), Member::new());
        let mut ops = with_a_duel_due(&me, &guest, &[]);
        let (a, b) = (guest.add("a"), guest.add("b"));
        let duel = me.duel("a", "b", 1, 170 * SECOND);
        ops.extend([a.clone(), b, duel.clone(), guest.pick(&duel, "a")]);
        ops.push(guest.take_back(&a));

        let step = step(&party(&me, &ops), &me.key, true, 170 * SECOND);

        assert_eq!(
            step,
            Step::CloseDuel {
                term: 1,
                duel: duel.id,
                winner: None,
                a_votes: 1,
                b_votes: 0,
            }
        );
    }

    #[test]
    fn the_next_track_waits_for_an_open_duel() {
        let (me, guest) = (Member::new(), Member::new());
        let mut ops = with_a_duel_due(&me, &guest, &["a", "b"]);
        ops.push(me.duel("a", "b", 1, 190 * SECOND));

        assert_eq!(
            step(&party(&me, &ops), &me.key, true, 182 * SECOND),
            Step::Wait {
                until: Some(190 * SECOND)
            },
            "the track is over, the duel is not"
        );
    }

    #[test]
    fn a_track_in_an_open_duel_or_under_a_shield_is_not_dropped() {
        use crate::op::{Action, Purchase};
        let (me, ann, bo, cy) = (Member::new(), Member::new(), Member::new(), Member::new());
        let down = |member: &Member, id: &str| member.vote(id, 0, crate::op::Vote::Down);
        let mut ops = vec![claimed_at(&me, 0), ann.add("a"), ann.add("b")];
        for id in ["a", "b"] {
            ops.extend([down(&me, id), down(&bo, id), down(&cy, id)]);
        }
        let shield = ann.spend(Purchase::Shield {
            track: track("a"),
            round: 0,
        });
        let yes = me.op_at(
            SECOND,
            Action::SpendSettled {
                spend: shield.id,
                term: 1,
                accepted: true,
            },
        );
        ops.extend([shield, yes]);

        assert_eq!(
            step(&party(&me, &ops), &me.key, true, 2 * SECOND),
            Step::Drop {
                track: track("b"),
                term: 1
            },
            "a is shielded, b is not"
        );
        assert_eq!(
            step(
                &party(&me, &ops),
                &me.key,
                true,
                2 * SECOND + crate::spend::SHIELD_FOR
            ),
            Step::Drop {
                track: track("a"),
                term: 1
            },
            "the shield ran out"
        );

        ops.push(me.duel("a", "b", 1, 60 * SECOND));
        assert_eq!(
            step(&party(&me, &ops), &me.key, true, 2 * SECOND),
            Step::Wait {
                until: Some(60 * SECOND)
            },
            "both are in a duel"
        );
    }

    #[test]
    fn a_skip_closes_an_open_duel_at_once() {
        let (me, guest) = (Member::new(), Member::new());
        let mut ops = with_a_duel_due(&me, &guest, &["a", "b"]);
        let duel = me.duel("a", "b", 1, 170 * SECOND);
        let playing = ops.last().expect("a track plays").clone();
        ops.extend([duel.clone(), guest.pick(&duel, "a"), me.skip(&playing)]);

        assert_eq!(
            step(&party(&me, &ops), &me.key, true, 162 * SECOND),
            Step::CloseDuel {
                term: 1,
                duel: duel.id,
                winner: Some(track("a")),
                a_votes: 1,
                b_votes: 0,
            }
        );
    }

    #[test]
    fn a_new_player_closes_the_duel_the_last_one_left_open() {
        let (gone, me, guest) = (Member::new(), Member::new(), Member::new());
        let mut ops = with_a_duel_due(&gone, &guest, &["a", "b"]);
        let far_away = 10_000 * SECOND;
        let duel = gone.duel("a", "b", 1, far_away);
        ops.extend([duel.clone(), guest.pick(&duel, "b"), me.claim(2)]);

        assert_eq!(
            step(&party(&gone, &ops), &me.key, true, 200 * SECOND),
            Step::CloseDuel {
                term: 2,
                duel: duel.id,
                winner: Some(track("b")),
                a_votes: 0,
                b_votes: 1,
            },
            "the other player's clock says nothing here"
        );
    }
}
