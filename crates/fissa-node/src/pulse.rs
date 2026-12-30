//! The device's pulse: one count of everything a screen may show.
//!
//! It beats when an entry reaches the party, when the member signs in, when
//! a party nearby comes or goes, and when time alone changes what is true
//! (see `app::clock`). Whoever shows something waits for the next beat and
//! reads everything again. Nobody has to ask on a timer, and a beat that is
//! missed costs nothing: the next one says as much.

use std::sync::Arc;

use tokio::sync::watch;

#[derive(Clone)]
pub(crate) struct Pulse(Arc<watch::Sender<u64>>);

impl Default for Pulse {
    fn default() -> Self {
        Self(Arc::new(watch::channel(0).0))
    }
}

impl Pulse {
    /// Something changed. Say it after the change can be read.
    pub(crate) fn beat(&self) {
        self.0.send_modify(|count| *count += 1);
    }

    /// How often it has beaten. It only goes up while the app runs.
    pub(crate) fn count(&self) -> u64 {
        *self.0.borrow()
    }

    pub(crate) fn listen(&self) -> watch::Receiver<u64> {
        self.0.subscribe()
    }
}
