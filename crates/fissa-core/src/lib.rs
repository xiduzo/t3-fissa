//! Fissa's party model.
//!
//! Every member writes signed operations to a log of their own. This crate
//! turns any set of those operations into one party state, and gives the same
//! state to every member whatever order the operations arrived in.
//!
//! It does no I/O: no network, no clock, no storage, no Spotify. That is what
//! lets it build for `wasm32-unknown-unknown`, which CI checks.

pub mod queue;
