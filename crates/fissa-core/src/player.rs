//! What a device should do next for playback.
//!
//! [`step`] looks at the party and the clock and names one thing to do. The
//! node does it, the party changes, and the node asks again. Keeping the
//! decision here, with no Spotify and no network, is what lets every case be
//! tested.
//!
//! Near the end of a track the player **lines the next one up**: it writes
//! down which track follows and hands it to its speaker's own queue, so the
//! speaker moves on by itself if this device misses the moment. From then on
//! the next track is fixed, and at the end the player follows its speaker
//! (see [`follow`]) where it used to start the track.
//!
//! A player that is **away** may be stopped by its system at any moment. It
//! hands its speaker the next [`HAND_AHEAD`] tracks at once, so the music goes
//! on while it sleeps, and writes down what played when it wakes.

use std::cmp::Ordering;

use p2panda_core::{Hash, VerifyingKey};

use crate::duel::{DUEL_LEAD, DUEL_MARGIN, DUEL_WINDOW};
use crate::op::{Ending, TrackId};
use crate::party::{Party, Play};

mod follow;

pub use follow::{
    follow, may_line_up, Follow, Followed, Heard, Tried, Tries, HAND_AHEAD, LINE_UP_LEAD,
    LINE_UP_MARGIN, LOOK_EVERY, LOOK_EVERY_LATER, SPEAKER_LAG,
};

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
    /// Record this track as the next one to follow and hand it to the
    /// speaker's own queue, if the speaker plays `playing` (see
    /// [`may_line_up`]). If it does not, ask again in a moment.
    LineUp {
        track: TrackId,
        term: u64,
        playing: TrackId,
    },
    /// The speaker holds tracks and the time of one has come: look at the
    /// speaker and let [`follow`] decide.
    Follow(Follow),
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
/// to a Spotify Premium account and its owner allows it. `away` says that the
/// system may stop this app soon.
#[must_use]
pub fn step(party: &Party, me: &VerifyingKey, can_play: bool, away: bool, now: u64) -> Step {
    let next = party.queue.first();
    let may_start = party.may_start(now);

    match &party.player {
        Some(player) if player.member == *me => as_player(party, player.term, away, now),
        // With nothing to play there is nothing to take over for.
        _ if !can_play || next.is_none() || !may_start => Step::Wait { until: None },
        None => Step::Claim { term: 1 },
        Some(player) => {
            // The tracks the player lined up play without the player. Taking
            // over before they are through would put two speakers on.
            let done = party.speaker_done_at().unwrap_or_default();
            let quiet_since = done.max(player.claimed_at);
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
fn as_player(party: &Party, term: u64, away: bool, now: u64) -> Step {
    if let Some(step) = bookkeeping(party, term, away, now) {
        return step;
    }
    let next = party.queue.first();
    let last = party.now_playing();
    let ends = last.map(Play::ends_at);

    if let Some(play) = last.filter(|play| now < play.ends_at() && !stopped(party)) {
        return while_it_plays(party, play, term, away, now);
    }
    // The duel says what plays next, so the next track waits for it.
    if let Some(duel) = party.open_duel() {
        return Step::Wait {
            until: Some(duel.closes_at),
        };
    }
    if let Some(follow) = last.and_then(|play| handed(party, play, now)) {
        return Step::Follow(follow);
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

/// What the player does while a track plays: open a duel that is due, then
/// line the next track up, each when the track is near its end. A player
/// that is away opens no duel and lines up at once, until its speaker holds
/// enough.
fn while_it_plays(party: &Party, play: &Play, term: u64, away: bool, now: u64) -> Step {
    let until = play.ends_at();
    let left = until - now;
    let mut wake = until;
    // Once the next track is lined up a duel cannot change it any more.
    let fixed = !party.lined_up.is_empty();
    if let Some((a, b, call)) = party.next_duel().filter(|_| !fixed && !away) {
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
    if let Some(duel) = party.open_duel() {
        return Step::Wait {
            until: Some(wake.min(duel.closes_at)),
        };
    }
    let room = if away {
        party.lined_up.len() < HAND_AHEAD
    } else {
        !fixed
    };
    if let Some(next) = to_line_up(party).filter(|_| room) {
        if left > LINE_UP_LEAD && !away {
            wake = wake.min(until - LINE_UP_LEAD);
        } else if left >= LINE_UP_MARGIN {
            return Step::LineUp {
                track: next.clone(),
                term,
                playing: play.track.clone(),
            };
        }
    }
    Step::Wait { until: Some(wake) }
}

/// The track to hand over behind what the speaker holds already, if it may
/// still start when that is through.
fn to_line_up(party: &Party) -> Option<&TrackId> {
    let held = &party.lined_up;
    let starts_at = party.speaker_done_at()?;
    // What is lined up already is the last track the host asked for.
    let last_is_held = matches!(party.ending, Some(closing) if closing.how == Ending::LastTrack)
        && held.iter().any(|next| next.stands);
    if last_is_held || !party.may_start(starts_at) {
        return None;
    }
    let mut waiting = party.queue.iter().map(|queued| &queued.track);
    waiting.find(|track| held.iter().all(|next| next.track != **track))
}

/// What the player follows its speaker with, when the speaker holds tracks
/// and this play is over or was skipped.
///
/// A party the host ended at once has nothing to follow: the music stops.
fn handed(party: &Party, play: &Play, now: u64) -> Option<Follow> {
    if party.lined_up.is_empty() {
        return None;
    }
    if matches!(party.ending, Some(closing) if closing.how == Ending::Now) {
        return None;
    }
    // A track that was lined up plays, whatever the ending says since. One
    // that was taken out makes room for the head of the queue.
    let wanted = if let Some(next) = party.lined_up.iter().find(|next| next.stands) {
        Some(next.track.clone())
    } else {
        let next = party.queue.first().filter(|_| party.may_start(now));
        next.map(|queued| queued.track.clone())
    };
    Some(Follow {
        term: party.player.as_ref()?.term,
        previous: play.track.clone(),
        previous_ms: play.duration_ms,
        held: party.lined_up.clone(),
        wanted,
        since: play.ends_at().min(now),
        skipped: play.skipped,
    })
}

/// Whether the host cut the music short: a skip of what plays, or an end
/// to the party at once.
fn stopped(party: &Party) -> bool {
    party.now_playing().is_some_and(|play| play.skipped)
        || matches!(party.ending, Some(closing) if closing.how == Ending::Now)
}

/// A duel to close, a spend to answer or a track to drop, if there is one.
/// A track that is lined up, shielded or in an open duel is not dropped.
///
/// A duel closes when its time is up. It closes at once when the host cut
/// the music short, because a skip does not wait for a vote, when the player
/// is away, because it may not be awake at the end of the vote and its speaker
/// needs the tracks now, and when an earlier player opened it, because its end
/// is on that player's clock.
fn bookkeeping(party: &Party, term: u64, away: bool, now: u64) -> Option<Step> {
    let waits = |track: &TrackId| party.queue.iter().any(|queued| queued.track == *track);
    let cut_short = away || stopped(party);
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
        queued.lined_up
            || queued.shielded_until.is_some_and(|until| now < until)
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
    use super::{step as step_when, *};
    use crate::op::{Action, Op};
    use crate::testing::{track, Member};

    const SECOND: u64 = 1_000_000;

    /// What a member whose app is on the screen does.
    fn step(party: &Party, me: &VerifyingKey, can_play: bool, now: u64) -> Step {
        step_when(party, me, can_play, false, now)
    }

    /// What a member whose app may be stopped soon does.
    fn step_away(party: &Party, me: &VerifyingKey, now: u64) -> Step {
        step_when(party, me, true, true, now)
    }

    /// A three-minute track started at a chosen time.
    fn started_at(player: &Member, id: &str, at: u64) -> Op {
        player.op_at(
            at,
            Action::TrackStarted {
                track: track(id),
                term: 1,
                duration_ms: 180_000,
                progress_ms: 0,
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
    fn the_player_starts_the_next_track_itself_when_it_was_not_lined_up() {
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
            step(&party, &me.key, true, end - 2 * SECOND),
            Step::Wait { until: Some(end) },
            "too little left for a hand-over to arrive in time"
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
            Step::LineUp {
                track: track("a"),
                term: 1,
                playing: track("song"),
            },
            "too late to decide it before the next track: the duel waits"
        );
    }

    #[test]
    fn a_duel_needs_two_tracks() {
        let (me, guest) = (Member::new(), Member::new());
        let ops = with_a_duel_due(&me, &guest, &["a"]);

        assert_eq!(
            step(&party(&me, &ops), &me.key, true, 150 * SECOND),
            Step::Wait {
                until: Some(181 * SECOND - LINE_UP_LEAD)
            },
            "nothing to wake up for but the line-up"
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

    /// A party where `me` plays "song" from second 1 to second 181, with
    /// these tracks waiting, in this order.
    fn playing_song(me: &Member, guest: &Member, waiting: &[&str]) -> Vec<Op> {
        let mut ops = vec![claimed_at(me, 0)];
        ops.extend(waiting.iter().map(|id| guest.add(id)));
        ops.push(started_at(me, "song", SECOND));
        ops
    }

    const ENDS: u64 = 181 * SECOND;

    fn line_up(id: &str) -> Step {
        Step::LineUp {
            track: track(id),
            term: 1,
            playing: track("song"),
        }
    }

    /// What the player follows its speaker with once "song" is over.
    fn following(party: &Party, me: &Member, now: u64) -> Follow {
        match step(party, &me.key, true, now) {
            Step::Follow(follow) => follow,
            other => panic!("the player follows its speaker: {other:?}"),
        }
    }

    fn held(follow: &Follow) -> Vec<&str> {
        let held = follow.held.iter();
        held.map(|next| next.track.0.as_str()).collect()
    }

    #[test]
    fn the_player_lines_the_next_track_up_twenty_seconds_before_the_end() {
        let (me, guest) = (Member::new(), Member::new());
        let ops = playing_song(&me, &guest, &["next", "later"]);
        let party = party(&me, &ops);

        assert_eq!(
            step(&party, &me.key, true, 60 * SECOND),
            Step::Wait {
                until: Some(ENDS - LINE_UP_LEAD)
            }
        );
        assert_eq!(
            step(&party, &me.key, true, ENDS - LINE_UP_LEAD),
            line_up("next")
        );
        assert_eq!(
            step(&party, &me.key, true, ENDS - LINE_UP_MARGIN),
            line_up("next"),
            "still, if the speaker was not ready before"
        );
        assert_eq!(
            step(&party, &guest.key, true, ENDS - LINE_UP_LEAD),
            Step::Wait {
                until: Some(ENDS + TAKEOVER_AFTER)
            },
            "only the player lines a track up"
        );
    }

    #[test]
    fn a_track_shorter_than_the_lead_is_lined_up_from_its_start() {
        let (me, guest) = (Member::new(), Member::new());
        let short = me.op_at(
            SECOND,
            Action::TrackStarted {
                track: track("song"),
                term: 1,
                duration_ms: 15_000,
                progress_ms: 0,
            },
        );
        let ops = [claimed_at(&me, 0), guest.add("next"), short];

        assert_eq!(
            step(&party(&me, &ops), &me.key, true, SECOND),
            line_up("next")
        );
    }

    #[test]
    fn a_track_added_in_the_last_seconds_is_lined_up_at_once() {
        let (me, guest) = (Member::new(), Member::new());
        let mut ops = playing_song(&me, &guest, &[]);
        assert_eq!(
            step(&party(&me, &ops), &me.key, true, ENDS - 10 * SECOND),
            Step::Wait { until: Some(ENDS) },
            "an empty queue has nothing to line up"
        );

        ops.push(guest.add("late"));

        assert_eq!(
            step(&party(&me, &ops), &me.key, true, ENDS - 10 * SECOND),
            line_up("late")
        );
    }

    #[test]
    fn a_lined_up_track_is_followed_and_not_started() {
        let (me, guest) = (Member::new(), Member::new());
        let mut ops = playing_song(&me, &guest, &["next", "later"]);
        ops.push(me.lined_up("next", 1));
        let party = party(&me, &ops);

        assert_eq!(
            step(&party, &me.key, true, ENDS - 10 * SECOND),
            Step::Wait { until: Some(ENDS) },
            "one line-up for each track that plays"
        );
        let follow = following(&party, &me, ENDS);
        assert_eq!(held(&follow), ["next"]);
        assert_eq!(follow.wanted, Some(track("next")));
        assert_eq!(
            (follow.previous, follow.previous_ms),
            (track("song"), 180_000)
        );
        assert_eq!((follow.since, follow.skipped), (ENDS, false));
        assert_eq!(follow.held[0].duration_ms, 180_000, "as the line-up says");
    }

    #[test]
    fn a_duel_is_decided_before_the_next_track_is_lined_up() {
        let (me, guest) = (Member::new(), Member::new());
        let mut ops = with_a_duel_due(&me, &guest, &["a", "b"]);
        let duel = me.duel("a", "b", 1, ENDS - 10 * SECOND);
        ops.extend([duel.clone(), guest.pick(&duel, "b")]);

        assert_eq!(
            step(&party(&me, &ops), &me.key, true, ENDS - 15 * SECOND),
            Step::Wait {
                until: Some(ENDS - 10 * SECOND)
            },
            "the duel says what plays next"
        );

        ops.push(me.close(&duel, 1, Some("b"), (0, 1)));
        assert_eq!(
            step(&party(&me, &ops), &me.key, true, ENDS - 10 * SECOND),
            line_up("b"),
            "the winner"
        );
    }

    #[test]
    fn no_duel_opens_once_the_next_track_is_lined_up() {
        let (me, guest) = (Member::new(), Member::new());
        let mut ops = with_a_duel_due(&me, &guest, &["a", "b", "c"]);
        ops.push(me.lined_up("a", 1));

        assert_eq!(
            step(&party(&me, &ops), &me.key, true, ENDS - 15 * SECOND),
            Step::Wait { until: Some(ENDS) },
            "a duel was due, and could no longer change what plays next"
        );
    }

    #[test]
    fn a_lined_up_track_is_not_dropped() {
        let (me, ann, bo, cy) = (Member::new(), Member::new(), Member::new(), Member::new());
        let down = |member: &Member| member.vote("next", 0, crate::op::Vote::Down);
        let mut ops = playing_song(&me, &ann, &["next"]);
        ops.extend([me.lined_up("next", 1), down(&me), down(&bo), down(&cy)]);

        assert_eq!(
            step(&party(&me, &ops), &me.key, true, ENDS - 5 * SECOND),
            Step::Wait { until: Some(ENDS) },
            "the speaker plays it anyway"
        );
    }

    #[test]
    fn a_skip_moves_the_speaker_on_to_the_lined_up_track() {
        let (me, guest) = (Member::new(), Member::new());
        let mut ops = playing_song(&me, &guest, &["next"]);
        let playing = ops.last().expect("a track plays").clone();
        ops.extend([me.lined_up("next", 1), me.skip(&playing)]);
        let now = ENDS - 8 * SECOND;

        let follow = following(&party(&me, &ops), &me, now);

        assert!(follow.skipped);
        assert_eq!(follow.since, now, "not when the track would have ended");
        assert_eq!(follow.wanted, Some(track("next")));
    }

    #[test]
    fn a_lined_up_track_plays_even_when_the_wind_down_ran_out() {
        use crate::op::HostAction;
        let (me, guest) = (Member::new(), Member::new());
        let wind_down = |until| {
            me.host(
                0,
                HostAction::End {
                    how: Some(Ending::WindDown { until }),
                },
            )
        };
        let mut ops = playing_song(&me, &guest, &["next"]);
        ops.push(wind_down(ENDS - SECOND));
        assert_eq!(
            step(&party(&me, &ops), &me.key, true, ENDS - 10 * SECOND),
            Step::Wait { until: Some(ENDS) },
            "it would start after the wind-down: not lined up"
        );

        ops.push(me.lined_up("next", 1));
        let party = party(&me, &ops);

        assert_eq!(
            following(&party, &me, ENDS).wanted,
            Some(track("next")),
            "lined up before the host said so"
        );
        assert!(!party.over(ENDS), "the party is not over before it");
    }

    #[test]
    fn ending_the_party_now_stops_the_music_with_a_track_lined_up() {
        use crate::op::HostAction;
        let (me, guest) = (Member::new(), Member::new());
        let mut ops = playing_song(&me, &guest, &["next"]);
        let end = HostAction::End {
            how: Some(Ending::Now),
        };
        ops.extend([me.lined_up("next", 1), me.host(0, end)]);
        let party = party(&me, &ops);

        assert_eq!(
            step(&party, &me.key, true, ENDS - 5 * SECOND),
            Step::Stop { until: ENDS }
        );
        assert_eq!(
            step(&party, &me.key, true, ENDS),
            Step::Wait { until: None }
        );
    }

    #[test]
    fn a_lined_up_track_that_was_taken_out_makes_room_for_the_next() {
        let (me, guest) = (Member::new(), Member::new());
        let mut ops = playing_song(&me, &guest, &[]);
        let added = guest.add("next");
        ops.extend([added.clone(), guest.add("third"), me.lined_up("next", 1)]);
        ops.push(guest.take_back(&added));
        let party = party(&me, &ops);

        assert_eq!(
            step(&party, &me.key, true, ENDS - 5 * SECOND),
            Step::Wait { until: Some(ENDS) },
            "nothing else is handed to the speaker: its queue is not empty"
        );
        let follow = following(&party, &me, ENDS);
        assert_eq!(held(&follow), ["next"]);
        assert_eq!(follow.wanted, Some(track("third")));
    }

    #[test]
    fn a_new_player_starts_the_track_the_last_one_lined_up() {
        let (gone, me, guest) = (Member::new(), Member::new(), Member::new());
        let mut ops = playing_song(&gone, &guest, &["next"]);
        ops.push(gone.lined_up("next", 1));
        let before = party(&gone, &ops);
        let through = ENDS + 180 * SECOND;

        assert_eq!(
            step(&before, &me.key, true, ENDS + TAKEOVER_AFTER),
            Step::Wait {
                until: Some(through + TAKEOVER_AFTER)
            },
            "the lined-up track plays without the player"
        );
        assert_eq!(
            step(&before, &me.key, true, through + TAKEOVER_AFTER),
            Step::Claim { term: 2 }
        );

        ops.push(me.claim(2));
        assert_eq!(
            step(&party(&gone, &ops), &me.key, true, through + TAKEOVER_AFTER),
            Step::Start {
                track: track("next"),
                term: 2
            },
            "nothing is in the queue of this player's speaker"
        );
    }
    #[test]
    fn a_player_that_is_away_lines_three_tracks_up_at_once() {
        let (me, guest) = (Member::new(), Member::new());
        let mut ops = playing_song(&me, &guest, &["a", "b", "c", "d"]);
        let now = 30 * SECOND;

        for next in ["a", "b", "c"] {
            assert_eq!(step_away(&party(&me, &ops), &me.key, now), line_up(next));
            ops.push(me.lined_up(next, 1));
        }

        let party = party(&me, &ops);
        assert_eq!(
            step_away(&party, &me.key, now),
            Step::Wait { until: Some(ENDS) },
            "enough"
        );
        assert_eq!(
            step(&party, &me.key, true, ENDS - 10 * SECOND),
            Step::Wait { until: Some(ENDS) },
            "back again: what was handed over stays as it is"
        );
    }

    #[test]
    fn a_player_that_is_away_lines_more_up_as_tracks_play() {
        let (me, guest) = (Member::new(), Member::new());
        let mut ops = playing_song(&me, &guest, &["a", "b", "c", "d", "e"]);
        ops.extend(["a", "b", "c"].map(|id| me.lined_up(id, 1)));
        ops.push(started_at(&me, "a", ENDS));
        let party = party(&me, &ops);
        let now = ENDS + SECOND;

        let next = Step::LineUp {
            track: track("d"),
            term: 1,
            playing: track("a"),
        };
        assert_eq!(step_away(&party, &me.key, now), next);
        assert_eq!(
            step(&party, &me.key, true, ENDS + 170 * SECOND),
            Step::Wait {
                until: Some(ENDS + 180 * SECOND)
            },
            "a player who is here waits until its speaker holds nothing"
        );
    }

    #[test]
    fn a_track_that_was_taken_out_still_takes_a_place_in_the_speaker() {
        let (me, guest) = (Member::new(), Member::new());
        let mut ops = playing_song(&me, &guest, &[]);
        let gone = guest.add("a");
        ops.push(gone.clone());
        ops.extend(["b", "c", "d"].map(|id| guest.add(id)));
        ops.extend(["a", "b", "c"].map(|id| me.lined_up(id, 1)));
        ops.push(guest.take_back(&gone));
        let party = party(&me, &ops);

        assert_eq!(
            step_away(&party, &me.key, 30 * SECOND),
            Step::Wait { until: Some(ENDS) }
        );
        let follow = following(&party, &me, ENDS);
        assert_eq!(held(&follow), ["a", "b", "c"]);
        assert_eq!(
            follow.wanted,
            Some(track("b")),
            "the next one the speaker holds, not the head of what waits behind"
        );
    }

    #[test]
    fn a_player_that_is_away_does_not_wait_for_a_duel() {
        let (me, guest) = (Member::new(), Member::new());
        let mut ops = with_a_duel_due(&me, &guest, &["a", "b"]);
        assert_eq!(
            step_away(&party(&me, &ops), &me.key, ENDS - 20 * SECOND),
            line_up("a"),
            "a duel is due, and nobody may be awake to close it"
        );

        let duel = me.duel("a", "b", 1, ENDS - 10 * SECOND);
        ops.extend([duel.clone(), guest.pick(&duel, "b")]);
        assert_eq!(
            step_away(&party(&me, &ops), &me.key, ENDS - 19 * SECOND),
            Step::CloseDuel {
                term: 1,
                duel: duel.id,
                winner: Some(track("b")),
                a_votes: 0,
                b_votes: 1,
            },
            "with the picks it has"
        );
    }

    #[test]
    fn only_tracks_that_may_still_start_are_lined_up_ahead() {
        use crate::op::HostAction;
        let (me, guest) = (Member::new(), Member::new());
        let before = playing_song(&me, &guest, &["a", "b", "c"]);
        let ending = |how| {
            let does = HostAction::End { how: Some(how) };
            me.op_at(20 * SECOND, Action::Host { term: 0, does })
        };
        let next = |end: &Op, held: &[&str]| {
            let mut ops = before.clone();
            ops.push(end.clone());
            ops.extend(held.iter().map(|id| me.lined_up(id, 1)));
            step_away(&party(&me, &ops), &me.key, 30 * SECOND)
        };
        let enough = Step::Wait { until: Some(ENDS) };

        let wind_down = ending(Ending::WindDown {
            until: ENDS + 200 * SECOND,
        });
        assert_eq!(next(&wind_down, &[]), line_up("a"));
        assert_eq!(next(&wind_down, &["a"]), line_up("b"));
        assert_eq!(next(&wind_down, &["a", "b"]), enough, "c starts too late");

        let last = ending(Ending::LastTrack);
        assert_eq!(next(&last, &[]), line_up("a"));
        assert_eq!(next(&last, &["a"]), enough, "a is the last one");
    }

    #[test]
    fn nobody_takes_over_while_the_speaker_plays_what_it_holds() {
        let (away, me, guest) = (Member::new(), Member::new(), Member::new());
        let mut ops = playing_song(&away, &guest, &["a", "b", "c", "d"]);
        ops.extend(["a", "b", "c"].map(|id| away.lined_up(id, 1)));
        let party = party(&away, &ops);
        let take_over_at = ENDS + 3 * 180 * SECOND + TAKEOVER_AFTER;

        assert_eq!(
            step(&party, &me.key, true, take_over_at - 1),
            Step::Wait {
                until: Some(take_over_at)
            }
        );
        assert_eq!(
            step(&party, &me.key, true, take_over_at),
            Step::Claim { term: 2 }
        );
    }

    /// Lets the player write down all it missed, its speaker saying `heard`.
    fn wake(me: &Member, ops: &mut Vec<Op>, heard: Option<&Heard>, now: u64) -> Step {
        loop {
            let next = step(&party(me, ops), &me.key, true, now);
            let Step::Follow(from) = &next else {
                return next;
            };
            let Followed::Started {
                track,
                duration_ms,
                progress_ms,
            } = follow(from, heard, &Tries::new(), now)
            else {
                return next;
            };
            let play = Action::TrackStarted {
                track,
                term: from.term,
                duration_ms,
                progress_ms,
            };
            ops.push(me.op_at(now, play));
        }
    }

    #[test]
    fn a_player_that_slept_leaves_the_party_as_if_it_had_been_awake() {
        let (me, guest, bo) = (Member::new(), Member::new(), Member::new());
        let mut before = playing_song(&me, &guest, &["a", "b", "c", "d"]);
        before.extend(["a", "b", "c"].map(|id| me.lined_up(id, 1)));
        before.extend([bo.up("a"), bo.up("b"), me.up("b"), bo.up("c")]);
        let at = |tracks: u64| ENDS + tracks * 180 * SECOND;
        let now = at(2) + 30 * SECOND;
        let mut live = before.clone();
        live.extend([("a", 0), ("b", 1), ("c", 2)].map(|(id, n)| started_at(&me, id, at(n))));
        let mut slept = before;

        let on_c = Heard {
            track: Some(track("c")),
            progress_ms: 30_000,
            playing: true,
        };
        let then = wake(&me, &mut slept, Some(&on_c), now);

        let (live, slept) = (party(&me, &live), party(&me, &slept));
        let told = |party: &Party| -> Vec<(TrackId, u64, u64, i64, Option<VerifyingKey>)> {
            let plays = party.plays.iter();
            plays
                .map(|play| {
                    let (from, to) = (play.started_at, play.ends_at());
                    (play.track.clone(), from, to, play.score, play.added_by)
                })
                .collect()
        };
        assert_eq!(told(&slept), told(&live));
        assert_eq!(slept.balance(&guest.key), live.balance(&guest.key));
        assert_eq!(slept.queue, live.queue);
        for id in ["a", "b", "c", "d"] {
            assert_eq!(slept.round(&track(id)), live.round(&track(id)));
        }
        assert_eq!((slept.lined_up, slept.plays_since_duel), (vec![], 4));
        assert_eq!(
            then,
            Step::Wait {
                until: Some(at(3) - LINE_UP_LEAD)
            },
            "and it goes on as always"
        );
    }

    #[test]
    fn a_player_that_slept_past_the_end_of_all_it_held_starts_the_next_track() {
        let (me, guest) = (Member::new(), Member::new());
        let mut ops = playing_song(&me, &guest, &["a", "b", "c", "d"]);
        ops.extend(["a", "b", "c"].map(|id| me.lined_up(id, 1)));

        let then = wake(&me, &mut ops, None, ENDS + 3 * 180 * SECOND + 60 * SECOND);

        assert_eq!(party(&me, &ops).plays.len(), 4);
        assert_eq!(
            then,
            Step::Start {
                track: track("d"),
                term: 1
            }
        );
    }
}
