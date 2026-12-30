//! What is pushed out of the node: the view for the screens, the glance for
//! outside the app (ADR-0013).
//!
//! A reader keeps a place, [`Seen`], and asks for what is newer. The call
//! sleeps until there is something. It gives the whole state and not what
//! happened, so a reader that missed ten changes needs one answer.

use std::time::{Duration, Instant};

use super::{glance, locked, App, Glance, View};
use crate::node;

/// The least time between two answers to one reader. The first change goes
/// out at once. A device that joins takes in hundreds of entries, and a
/// screen needs the end of that and not every step.
const BREATH: Duration = Duration::from_millis(50);

/// What one reader was given last.
#[derive(Debug)]
pub struct Seen<T> {
    beat: Option<u64>,
    what: Option<T>,
    at: Option<Instant>,
}

impl<T> Default for Seen<T> {
    fn default() -> Self {
        Self {
            beat: None,
            what: None,
            at: None,
        }
    }
}

impl App {
    /// The view, once it is newer than the one this reader has. `None` when
    /// nothing changed within `wait`. The first answer comes at once.
    pub fn next_view(&self, seen: &mut Seen<()>, wait: Duration) -> Option<View> {
        self.beat_after(seen, Instant::now() + wait)?;
        seen.at = Some(Instant::now());
        Some(self.view())
    }

    /// The same for the glance. A change that a glance does not show is
    /// slept through.
    pub fn next_glance(&self, seen: &mut Seen<Glance>, wait: Duration) -> Option<Glance> {
        let until = Instant::now() + wait;
        loop {
            self.beat_after(seen, until)?;
            let glance = self.glance();
            if seen.what.as_ref() != Some(&glance) {
                seen.at = Some(Instant::now());
                seen.what = Some(glance.clone());
                return Some(glance);
            }
        }
    }

    #[must_use]
    pub fn glance(&self) -> Glance {
        let party = locked(&self.joined)
            .as_ref()
            .map(|joined| joined.fissa.party());
        Glance {
            party: party.map(|party| glance::of(&party, &self.me(), node::now())),
            sign_in: self.turn.now(),
        }
    }

    /// Sleeps until the pulse has beaten since the reader's last answer, and
    /// moves the reader's place to now. `None` when it did not beat in time.
    ///
    /// The place moves before the state is read: a change that lands in
    /// between is given twice and never missed.
    fn beat_after<T>(&self, seen: &mut Seen<T>, until: Instant) -> Option<()> {
        let mut beats = self.pulse.listen();
        let last = seen.beat;
        let breath = seen.at.map(|at| at + BREATH);
        self.runtime.block_on(async {
            let beaten = beats.wait_for(|beat| Some(*beat) != last);
            tokio::time::timeout_at(until.into(), beaten)
                .await
                .ok()?
                .ok()?;
            if let Some(breath) = breath {
                tokio::time::sleep_until(breath.into()).await;
            }
            Some(())
        })?;
        seen.beat = Some(self.pulse.count());
        Some(())
    }
}

#[cfg(test)]
mod tests;
