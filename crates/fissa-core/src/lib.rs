//! Fissa's party model.
//!
//! Every member writes signed operations to a log of their own. This crate
//! turns any set of those operations into one party state, and gives the same
//! state to every member whatever order the operations arrived in.
//!
//! It does no I/O: no network, no clock, no storage, no Spotify. That is what
//! lets it build for `wasm32-unknown-unknown`, which CI checks.

pub mod hosting;
pub mod op;
pub mod party;
pub mod player;
#[cfg(test)]
mod testing;
pub mod wire;

pub use hosting::Host;
pub use op::{Action, Ending, HostAction, Op, Rules, TrackId, TrackInfo, Vote};
pub use party::{
    Closing, Dropped, Member, Party, Play, Player, Queued, Spots, Unsettled, HOUR, NAME_LENGTH,
    SKIP_PENALTY, STARTING_BALANCE,
};
pub use player::{step, Step, TAKEOVER_AFTER};
