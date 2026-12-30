//! The clock as a change like any other.
//!
//! Some of what a screen shows becomes untrue with nobody doing anything: a
//! track runs out, a spot comes back, a shield ends. One task for each party
//! sleeps until the next of those moments and beats the device's pulse, so
//! that whoever waits for a change hears of it.

use std::sync::Weak;
use std::time::Duration;

use fissa_core::{Ending, Party, Purchase, DUEL_MARGIN, DUEL_WINDOW, HOUR, TAKEOVER_AFTER};
use p2panda_core::VerifyingKey;

use crate::node::{self, Fissa};
use crate::pulse::Pulse;

/// The longest sleep. A phone's own clock runs on while the phone sleeps and
/// the one a task sleeps by does not, so a long sleep would end late.
const AT_MOST: Duration = Duration::from_secs(60);

/// Beats the pulse at each such moment, until the party is let go.
pub(super) async fn run(fissa: Weak<Fissa>, pulse: Pulse) {
    let mut beats = pulse.listen();
    let Some(mut changes) = fissa.upgrade().map(|fissa| fissa.changes()) else {
        return;
    };
    loop {
        beats.borrow_and_update();
        changes.borrow_and_update();
        // The party is read without holding on to it, or it could never be
        // let go.
        let Some(next) = fissa
            .upgrade()
            .map(|fissa| next_moment(&fissa.party(), &fissa.me(), node::now()))
        else {
            return;
        };
        loop {
            let left = next.map(|at| Duration::from_micros(at.saturating_sub(node::now())));
            if left == Some(Duration::ZERO) {
                pulse.beat();
                break;
            }
            tokio::select! {
                () = tokio::time::sleep(left.unwrap_or(AT_MOST).min(AT_MOST)) => {}
                _ = beats.changed() => break,
                // An error means the device let the party go.
                party = changes.changed() => if party.is_err() {
                    return;
                } else {
                    break;
                },
            }
        }
    }
}

/// The next moment after `now`, in microseconds, at which this member's view
/// of the party changes by the clock alone.
fn next_moment(party: &Party, me: &VerifyingKey, now: u64) -> Option<u64> {
    let ends = party.now_playing().map(fissa_core::Play::ends_at);
    let plays = ends.into_iter().flat_map(|ends| {
        // From here on it is too late to buy a duel.
        let too_late = ends.saturating_sub(DUEL_WINDOW + DUEL_MARGIN) + 1;
        [too_late, ends]
    });
    let wound_down = party.ending.and_then(|closing| match closing.how {
        Ending::WindDown { until } => Some(until),
        Ending::LastTrack | Ending::Now => None,
    });
    let shields = party
        .queue
        .iter()
        .filter_map(|queued| queued.shielded_until);
    let cuts = party
        .spent
        .iter()
        .filter(|spent| spent.by == *me && matches!(spent.buys, Purchase::CutTheLine { .. }))
        .map(|spent| spent.settled_at.saturating_add(HOUR));
    // Asked as of the start of time, so that it still answers once the music
    // has stopped: an ending party is over a while after that.
    let given_up = party
        .music_until(0)
        .map(|done| done.saturating_add(TAKEOVER_AFTER));
    plays
        .chain(wound_down)
        .chain(shields)
        .chain(cuts)
        .chain(party.on_air(now).map(|heard| heard.ends_at()))
        .chain(party.music_until(now))
        .chain(given_up)
        .chain(party.spots_change_at(me, now))
        .filter(|at| *at > now)
        .min()
}

#[cfg(test)]
mod tests;
