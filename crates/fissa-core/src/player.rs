//! What a device should do next for playback.
//!
//! [`step`] looks at the party and the clock and names one thing to do. The
//! node does it, the party changes, and the node asks again. Keeping the
//! decision here, with no Spotify and no network, is what lets every case be
//! tested.

use p2panda_core::{Hash, VerifyingKey};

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
    let last = party.now_playing();
    let ends = last.map(crate::party::Play::ends_at);
    let may_start = party.may_start(now);

    match &party.player {
        Some(player) if player.member == *me => {
            let term = player.term;
            if let Some(spend) = party.unsettled.first() {
                return Step::Settle {
                    spend: spend.id,
                    term,
                    accepted: party.balance(&spend.by) >= i64::from(spend.amount),
                };
            }
            let skip_at = i64::from(party.rules.skip_at);
            if let Some(out) = party
                .queue
                .iter()
                .find(|queued| skip_at < 0 && queued.score <= skip_at)
            {
                return Step::Drop {
                    track: out.track.clone(),
                    term,
                };
            }
            let cut_short = last.is_some_and(|play| play.skipped);
            let stopped =
                cut_short || matches!(party.ending, Some(closing) if closing.how == Ending::Now);
            match (ends, next) {
                (Some(until), _) if now < until && !stopped => Step::Wait { until: Some(until) },
                (_, Some(queued)) if may_start => Step::Start {
                    track: queued.track.clone(),
                    term,
                },
                (Some(until), _) if now < until => Step::Stop { until },
                _ => Step::Wait { until: None },
            }
        }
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
        let (me, guest) = (Member::new(), Member::new());
        let covered = guest.spend(50);
        let ops = [me.add("song"), me.claim(1), covered.clone()];

        assert_eq!(
            step(&party(&me, &ops), &me.key, true, 0),
            Step::Settle {
                spend: covered.id,
                term: 1,
                accepted: true
            }
        );

        let too_much = guest.spend(1);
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
            "the first spend emptied the balance"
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
}
