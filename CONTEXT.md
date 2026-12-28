# Fissa

The collaborative listening party. Guests queue tracks, the crowd votes them up or
down, and the highest-scored track plays next. There is no server: the devices in the
room hold the party between them (see [ADR-0002](docs/adr/0002-the-party-is-a-fold-over-member-logs.md)).

## Language

### The party

**Fissa**:
A live listening party. Technically a topic that devices sync on, plus the group of who
may write to it.
_Avoid_: Room, session.

**Member**:
A device with a key pair, taking part in one Fissa. No account.
_Avoid_: User, participant.

**Operation**:
One signed fact in its author's own append-only log: a track added, a vote cast, a
track started. Operations are never edited or deleted.
_Avoid_: Event, message, command.

**Party**:
The state every member sees: queue, plays, player, points. A **fold** over all
operations a device has seen. Same operations in, same party out, on every device.
_Avoid_: "The server state", snapshot.

**Roster**:
Who is in the Fissa and with which **role**: owner, co-host or guest. Owner and
co-hosts are **hosts**. An input to the fold, taken from the access-control group.

**Invite**:
What a guest needs to join: which Fissa, and who owns it. A short text, shown as a
code and shared as a link. It is not a secret beyond that: whoever has it can join.
_Avoid_: PIN, room code.

**Node**:
The part of the app that holds the logs, syncs them with other devices and talks to
Spotify. One per device. The screens ask it for a **view** and tell it what the
member did (see [ADR-0003](docs/adr/0003-the-app-talks-to-the-node-in-strings.md)).
_Avoid_: Backend, client.

**View**:
Everything a screen shows, for this member: the party plus what is theirs in it
(their vote, their points, whether their device plays).

### Tracks

**Track**:
A queued song, named by its Spotify track id. It belongs to whoever added it first,
and it is shown as that member added it (name, artists, cover), so a device with no
Spotify sign-in can show the queue.
_Avoid_: Song, queue item.

**Round**:
One stretch of a track's life in the queue. Round 0 runs until the track first plays;
each play starts the next. Adds and votes name the round they are for.

**Vote**:
A member's up (+1) or down (−1) on a track in a round. One per member, track and
round; a later vote replaces it.

**Score**:
A track's net votes in its current round. Drives queue order, highest first. Starts
again from zero when the track plays.
_Avoid_: Rank, weight.

**Queue**:
The tracks waiting to play, in order. A track waits in its current round if it was
added for that round or holds a vote from it. The track that is playing does not wait.

### Playback

**Player**:
The one member whose Spotify account plays the music. Held as a **lease** with a
**term** number: any member with Spotify Premium can claim a higher term when the
player is gone.
_Avoid_: Host (that is a role), device (that is Spotify's speaker).

**Play**:
A track the player started. Only the holder of a term can record one, and the plays
are the only record of what played.

**Skip**:
A host cutting a play short.

**Speaker**:
Where the player's music comes out: a Spotify device of the member who is the player.

### Points

**Points**:
A per-Fissa currency. Everyone starts with 50. A track's owner earns each vote others
cast on it, earns its score again when it plays, and loses 5 when a host skips it. A
member's vote on their own track earns them nothing.
_Avoid_: Score (that belongs to a track), coins, credits.

**Spend**:
A request to pay points. It costs nothing until the player **settles** it, and the
first answer stands. Earning is eventual, spending is checked.

## Flagged ambiguities

- **What a spend buys** is undecided. The mechanism exists; no product use does yet.
- **A removed member** loses everything they wrote, including tracks others voted on.
  Whether their tracks should stay is open until removal is built on the group.
