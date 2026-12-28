//! Fissa's party model.
//!
//! Every member writes signed operations to a log of their own. This crate
//! turns any set of those operations into one party state, and gives the same
//! state to every member whatever order the operations arrived in.
//!
//! It does no I/O: no network, no clock, no storage, no Spotify. That is what
//! lets it build for `wasm32-unknown-unknown`, which CI checks.

pub mod duel;
pub mod hosting;
pub mod op;
pub mod party;
pub mod player;
pub mod spend;
#[cfg(test)]
mod testing;
pub mod wire;

pub use duel::{Call, Due, Duel, DuelResult, DUEL_LEAD, DUEL_MARGIN, DUEL_WINDOW};
pub use hosting::Host;
pub use op::{Action, Ending, HostAction, Op, Purchase, Rules, TrackId, TrackInfo, Vote};
pub use party::{
    Closing, Dropped, Member, Party, Pinned, Play, Player, Queued, Spots, HOUR, NAME_LENGTH,
    SKIP_PENALTY, STARTING_BALANCE,
};
pub use player::{step, Step, TAKEOVER_AFTER};
pub use spend::{Refusal, Spent, Unsettled, BOOST, SHIELD_FOR, SHIELD_FOR_TOP};
