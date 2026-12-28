---
status: accepted
supersedes: 0001
---

# The party is a fold over member logs, with no server

Fissa has no server of ours. Every member's device holds a key pair and an append-only
log of signed **operations** (a p2panda log). The devices in the room sync those logs
with each other. The **party** (queue, scores, what played, who the player is, points)
is a pure function of the operations a device has seen: `Party::fold` in
`crates/fissa-core`.

This replaces [ADR-0001](0001-fissa-track-wallet-aggregates.md). Its three aggregates,
its outbox and its row locks existed to coordinate writers through one database. There
is no database to coordinate through now.

## What follows from it

- **The fold must not depend on arrival order.** Two devices that have seen the same
  operations must show the same party, whatever order sync delivered them in. Every
  rule is written to make that true, and a test folds every ordering of a set of
  operations to check it.
- **A track has rounds.** A score has to start again from zero when a track plays, and
  nobody can say whether a vote came "before" a play. So adds and votes name the round
  they are for, and a play starts the next round.
- **One device decides what needs deciding.** Which track starts, and whether a spend
  is covered, cannot be merged. The **player** decides both and records the answer in
  its own log. The player is a lease with a term number, so another member can take
  over when the player leaves. The principle from ADR-0001 survives: earning is
  eventual, spending is checked.
- **The roster is an input.** Who is in the party, and who is a host, comes from the
  party's access-control group and is handed to the fold. The fold does not work out
  what a removal means when two devices disagree about order.
- **Bytes are the trust boundary.** p2panda checks a signature when it decodes a header
  from bytes and trusts the value afterwards. Everything from the network or disk
  enters through `wire::read`, which takes bytes.

## Consequences

- Nothing is hosted, so nothing has to be paid for or kept running.
- Only people in the room can join: devices reach each other over the same Wi-Fi or
  over Bluetooth, with no relay.
- The model compiles for WebAssembly and has no I/O, so it is tested without devices.
- A member with a modified app can write any operation their role allows. The rules
  limit the damage (one vote per member per round, votes for unreached rounds earn
  nothing, only the term's holder says what played), and a host can remove the member.
