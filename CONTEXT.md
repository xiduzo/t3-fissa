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
track started. Operations are never edited, and never deleted one by one: a device
**forgets** a whole Fissa or nothing.
_Avoid_: Event, message, command.

**Party**:
The state every member sees: queue, plays, player, points. A **fold** over all
operations a device has seen. Same operations in, same party out, on every device.
_Avoid_: "The server state", snapshot.

**Host**:
The one member who runs the Fissa: only they skip, take out other members' tracks,
remove members, set the rules and end the party. The member who started the Fissa is
its first host. A host **hands over** by naming the next one. Held in **terms**: term
0 is the starter's, each hand-over starts the next (see
[ADR-0004](docs/adr/0004-the-host-is-a-chain-of-hand-overs.md)).
_Avoid_: Owner, admin, co-host (there is one host at a time).

**Guest**:
A member who is not the host.

**Hello**:
A member saying they are here, and how to show them (name, picture). A member is
**here** from their hello until they **leave**. Leaving can take their tracks along.

**Forget**:
A device deleting everything it holds of a Fissa: every member's log, its own too.
It happens when the member leaves, and at a start of the app when nothing happened
in the Fissa for 30 days. Each device forgets by itself: the others keep what they
hold. A device that joins the same Fissa again writes nothing until its own log is
back from the others (see
[ADR-0012](docs/adr/0012-a-device-deletes-what-a-party-held.md)).
_Avoid_: Archive, expire, clear.

**Rules**:
What the host decides for everyone: the Fissa's name, how many **spots** a member has
per hour, the score at which a waiting track is dropped, whether there are duels, and
whether explicit tracks are allowed.

**Ending**:
The host's word that the party is closing: after one **last track**, as a **wind-down**
(no new tracks, the queue plays out until a time), or **now**. An ending can be called
off.

**Invite**:
What a guest needs to join: which Fissa, and who owns it. A short text, shown as a
code and shared as a link. It starts with the **protocol number** of the app that
wrote it. It is not a secret beyond that: whoever has it can join.
_Avoid_: PIN, room code.

**Protocol number**:
One number per version of the app that says which apps can be at one party: those
with the same number. It goes up when an older app could no longer take part. A
device that meets a party with another number does not join, and says who has to
update: the member (the party is **newer**) or the party's members (it is **older**)
(see [ADR-0011](docs/adr/0011-a-protocol-number-says-which-apps-can-be-at-one-party.md)).
_Avoid_: App version (several versions share one number), ABI version (that is
between the screens and the node).

**Beacon**:
What a member's device says to the local network about its party every few seconds:
the invite, the party's name, the host's name, how many members are here, what is
playing and which device says it. One member announces a party at a time: the host,
or a guest when the host has gone quiet. Nobody signs a beacon, so it is a hint and
not a fact (see
[ADR-0005](docs/adr/0005-parties-are-found-by-unsigned-beacons.md)).
_Avoid_: Advertisement, broadcast, ping.

**Nearby**:
The parties a device hears beacons of and is not in. A party leaves the list when a
beacon says it is over, or when none came for a while. A party with another protocol
number is listed too, after the ones the device can join.
_Avoid_: Discovery, lobby (the lobby is the channel the beacons travel on).

**Ask**:
A member's device without a Spotify sign-in asking the party to search Spotify for it.
A member who is signed in **answers** with the tracks: the host first, then the
player, then the others in turn. Asks and answers are signed by their sender and
written to no log (see
[ADR-0008](docs/adr/0008-a-member-without-spotify-searches-through-another-member.md)).
_Avoid_: Proxy search, relay, request (a request is what the app sends the node).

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
A queued song, named by its Spotify track id. In a round it belongs to whoever added
it first for that round, and it is shown as that member added it (name, artists,
cover), so a device with no Spotify sign-in can show the queue.
_Avoid_: Queue item. "Song" is what the screens say; the code says track.

**Spot**:
One add within the last hour. The rules say how many a member has. A track the party
voted out gives its spot back. The host is not held to the limit.

**Drop**:
The player taking a waiting track out because its score fell to the rules' limit. It
ends the track's round, like a play does.

**Round**:
One stretch of a track's life in the queue. Round 0 runs until the track first plays
or is dropped; each play or drop starts the next. Adds and votes name the round they
are for.

**Vote**:
A member's up (+1) or down (−1) on a track in a round. One per member, track and
round; a later vote replaces it.

**Score**:
A track's net votes in its current round, plus any **boost** bought for it. Drives
queue order, highest first. Starts again from zero when the track plays.
_Avoid_: Rank, weight.

**Queue**:
The tracks waiting to play, in order. A track waits in its current round if it was
added for that round or holds a vote from it. The track that is playing does not wait.
The **front of the queue** comes before the score: the track that is lined up, then
tracks that cut the line, in the order they did, then the winners of duels, in the
order the duels closed.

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
The host cutting a play short.

**Line-up**:
The player fixing the track that plays next, about 20 seconds before the current one
ends, and handing it to its speaker's own queue. From then on votes, purchases and
duels do not change what plays next, and the speaker moves on by itself if the
player's phone misses the moment (see
[ADR-0007](docs/adr/0007-the-next-track-is-lined-up-in-the-players-log.md)). A player
whose app is off the screen on an iPhone lines up three tracks at once
([ADR-0014](docs/adr/0014-an-away-player-hands-three-tracks-ahead.md)).
_Avoid_: Pre-queue, preload, hand-over (that is a host naming the next host).

**Speaker**:
Where the player's music comes out: a Spotify device of the member who is the player.
It has a queue of its own, which the party uses for what is lined up and nothing
else: one track, or three while the player is away.

### Points

**Points**:
A per-Fissa currency. Everyone starts with 50. A track's owner earns each vote others
cast on it, earns its score again when it plays, and loses 5 when the host skips it. A
member's vote on their own track earns them nothing.
_Avoid_: Score (that belongs to a track), coins, credits.

**Spend**:
A request to pay points for a **purchase**. It costs nothing, and buys nothing, until
the player **settles** it, and the first answer stands. Earning is eventual, spending
is checked. Every accepted spend is shown to everyone. Nothing is refunded.

**Purchase**:
What a spend buys, at a fixed price. All but the extra spot are for one of the
member's own waiting tracks, in its current round
(see [ADR-0006](docs/adr/0006-duels-and-spends-are-settled-by-the-player.md)):

- **Boost** (10): +3 on the track's score. It moves the track up and keeps it from
  being dropped, but it is not a vote: the owner earns nothing from it.
- **Cut the line** (40): the track goes to the front of the queue. Once an hour per
  member, on the player's clock.
- **Call a duel** (25): a duel between the track and the one after it.
- **Extra spot** (15): one more spot for an hour.
- **Skip shield** (20): the track cannot be dropped for 30 minutes. Only for the three
  members with the most points. The host can still skip it once it plays.

_Avoid_: Power-up, perk, item.

### Duels

**Duel**:
Two waiting tracks, ten seconds, one **pick** per member. The player opens it near the
end of the track that plays, closes it, and counts. The track with more picks goes to
the front of the queue; the other keeps its place. A tie changes nothing. A duel pays
no points. One is due after every so many plays (a rule; off is possible), and when a
member bought one.
_Avoid_: Battle, versus, poll.

**Pick**:
A member's choice in a duel. One per member and duel; a later one replaces it. A pick
the player had not received when it closed the duel does not change the result.
_Avoid_: Vote (that is the up or down on a track).

**Streak**:
How many duels in a row a member picked the winner of. Duels they sat out and duels
with no winner are passed over.

## Flagged ambiguities

- **The player is trusted with spends and duels.** It alone says whether a spend is
  accepted and how a duel went, and the fold does not check it. A changed app that is
  the player could accept anything or name any winner. The same already holds for
  what played.
- **"Skip" in "Skip shield"** is the party voting a track out (a **drop**), not the
  host's **skip**. The screens say "can't be skipped"; the code says shield and drop.
- **"Queue"** is the party's. Spotify's own queue is always "the speaker's queue".
  A track in the speaker's queue cannot be taken out, so a lined-up track that is
  taken out of the party is still heard for a moment.
- **The party's clock and the speaker can drift apart.** A listener who pauses or
  seeks in Spotify moves the speaker and not the party. The party looks at the speaker
  only around a line-up.
- **A removed member** loses everything they wrote, including tracks others voted on.
  The design says so ("their songs leave the queue"). Whether they can come back is
  undecided: today they cannot.
- **A host who vanishes** leaves the party without a host. Nobody can take the role
  over yet.
- **Spots are counted on each member's own clock**, and the app refuses an add over
  the limit; the fold does not. A changed app could add more.
- **A search is not private to the member who types it.** The ask of a member without
  Spotify goes to every device at the party, and the tracks that come back are what
  Spotify finds for the member who answered.
- **Nearby means "on this network"**, not "close by". The list is ordered by how many
  members are here: a device cannot tell how far away a party is.
- **Anyone on the network can join a party that is nearby.** The beacon carries the
  invite. A party that should stay private has no way to say so yet.
- **A party has the protocol number of the app that started it**, and every member
  has the same one. A member whose app updates to another number during the party is
  out of it.
- **Leaving is not being forgotten by the others.** A leave deletes the Fissa from
  the member's own device. What they wrote, their name and picture included, stays
  on the other devices until each of those forgets the Fissa.
- **A Fissa has no end date, and a device still gives it one.** A Fissa that nobody
  ended and that stays quiet for 30 days is forgotten by every device at its next
  start, and its invite then leads nowhere.
- **"Room"** is what the screens call a Fissa ("Room rules", "fits the room"). The
  code and these docs say Fissa.
