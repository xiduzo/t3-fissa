---
status: accepted
amends: 0002
---

# Duels and spends are settled by the player

The new design gives points a use ("Points that buy you the aux") and adds song duels:
two waiting tracks, ten seconds, one tap each, the winner plays next. Both need an
answer that every device agrees on, in a party where clocks differ and operations
arrive in any order: were the points there, did this vote come in time, who won.

[ADR-0002](0002-the-party-is-a-fold-over-member-logs.md) already has one member whose
records are final: the **player**, the holder of the highest player term. Spends and
duels use the same authority.

- A member asks with `Spend { buys }`. The price is fixed in the code, not in the
  operation. The player answers with `SpendSettled`, and the first answer stands. The
  fold applies what was accepted and does not judge it again.
- The player opens a duel with `DuelOpened { a, b, closes_at }` and closes it with
  `DuelClosed { winner, a_votes, b_votes }`. Members pick with `DuelVote`. The result
  is what the player wrote, not a count the fold makes.

## The rules

**Spends**

- A purchase for a track names the track **and its round**, and only the track's
  owner can make it. It never carries over to a later stay of that track in the queue.
- **Boost** adds 3 to the score. Boosts add up. A boost orders the queue and counts
  against the drop limit, but it is not a vote: the owner earns no points from it, and
  the score a play is recorded with leaves it out. Points cannot buy points.
- **Cut the line** puts the track at the front of the queue. Tracks at the front are
  ordered by when they got there: an earlier cut stays ahead of a later one. A member
  can cut once an hour, counted on the player's clock from its last yes.
- **Extra spot** raises the member's spot limit by one for an hour from the spend, on
  their own clock, like the adds it is counted against.
- **Skip shield** keeps a track from being dropped for 30 minutes from the player's
  yes. Only the three members with the most points can buy one. It does not stop the
  host from skipping the track once it plays.
- **Call a duel** asks for a duel between the member's track and the one after it. The
  player refuses when nothing plays or the track that plays has under 12 seconds left,
  so points are not lost to timing.
- The player accepts a spend when the points are there and the purchase still makes
  sense; otherwise it refuses and nothing is paid. The app checks the same before it
  sends, and counts points promised to spends that wait for an answer.
- **Nothing is refunded.** A boost on a track that is then taken back is spent; a
  bought duel whose track leaves the queue lapses.

**Duels**

- **When.** A duel is due after every `duel_every` plays since the last one opened,
  and when a member bought one. The player opens it once the playing track has 25
  seconds left, and only while at least 12 are left (10 to vote, 2 to spare), so the
  result is in before the next track starts. If it cannot open in time it waits for
  the next track. One duel at a time, and none while the host is ending the party.
- **Who.** By the rules: the first two waiting tracks that did not cut the line. A
  track that paid to play next is not put up for a vote. Bought: the buyer's track and
  the one after it.
- **Picks.** One per member; the latest in their own log counts. A pick for a track
  that is not in the duel counts for nothing. A removed member's pick is not heard.
- **Closing.** At `closes_at` on its own clock the player counts the picks it has and
  writes the result. **A pick that arrives later does not change it.** A skip by the
  host closes an open duel at once. So does a new player with a duel the last one left
  open: `closes_at` is on a clock it does not have.
- **Winning.** More picks wins and goes to the front of the queue, behind every track
  that cut the line. The loser keeps its place and its score. A tie has no winner and
  changes nothing, and so does a duel in which a track left the queue (taken back,
  owner removed or gone home with their tracks). A winner that played or was dropped
  before the close wins nothing for its next round.
- **Drops.** A track in an open duel is not dropped. Before and after it is.
- **Points.** A duel pays nothing to anyone.
- **Streak.** Duels in a row a member picked the winner of, counted back from the
  latest. Duels they sat out and duels with no winner are passed over. A pick that came
  too late to count still counts for the member's own streak.

## Why

- **One clock, one count.** "Within ten seconds" has no meaning across phones whose
  clocks differ and whose messages arrive late. The player's clock already decides
  when a track is over; it now also decides when a duel is.
- **The result does not change after the fact.** If the fold counted picks itself, a
  pick that synced a minute later would flip a winner that already played. With the
  result written down, every device shows the same winner as soon as it has that one
  operation.
- **Order of arrival does not matter.** Accepted spends and duel results are ordered
  as the players wrote them (term, then position in the player's log), like plays.
  The fold stays a function of the set of operations.
- **Cheap to cheat-proof where it can be.** Prices are not in the operation, one pick
  per member is enforced by the fold, and a purchase names its round, so replaying or
  editing operations buys nothing.

## What it costs

- **The player is trusted more.** A changed app that is the player can accept a spend
  nobody can afford, or name any winner. It could already claim any track played. A
  check in the fold would need the balance at a point in time, which members' logs do
  not share.
- **Nothing happens without a player.** With nobody playing, spends wait and no duel
  opens. The app shows a waiting spend as pending.
- **A vote can be lost.** A pick sent in the last second may reach the player after it
  closed the duel. The screen should stop taking picks a little before `closes_at`.
- **Up to ten seconds of quiet.** If a duel is still open when the track ends (the
  player's device was slow, or a new player took over), the next track waits for it.
- **Timestamps are claims.** The extra spot and the hourly cut lean on clocks: the
  spot on the buyer's, the cut on the player's. A member who lies about their clock can
  stretch a bought spot, as they already can with the spots themselves.
- **Wire change.** `Spend` now carries what it buys in place of an amount. Nothing
  had shipped that wrote one.
