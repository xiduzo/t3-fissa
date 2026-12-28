---
status: accepted
---

# Parties are found by unsigned beacons on one gossip topic

The new design opens on "Fissas nearby": a device that is in no party lists the
parties on its network, each with its name, its host, how many members are here and
what is playing, and joins one with a tap. Until now a device needed the invite
first.

Every device opens one gossip topic, the **lobby**, named after the network id. A
member's device says a **beacon** there every three seconds and when what it says
changes: the invite, the party's name, the host's name, the number of members here
and the track that plays. A device keeps the newest beacon of each party, at most 32
of them, and forgets a party it has not heard for fifteen seconds. A beacon that
says "over" takes a party off the list at once: a device says it when the party
ends, and when it leaves a party in which nobody else is here.

One member announces a party at a time. The host always does. A guest does only
when it has heard no beacon of its party for two to three intervals. Each guest
waits a little longer or shorter than the next, by its key.

## Why

- **Nothing new to run.** The node already finds devices by mDNS and already runs
  gossip for sync. Two devices that open the same topic are joined by the discovery
  that is there: they tell each other their topics, and gossip connects devices that
  share one. A test proves this with two apps that are told nothing about each other.
- **Gossip, not a log.** A beacon is worth nothing ten seconds later. Nothing is
  stored and nothing is synced, so a device that listens for an evening holds 32
  beacons and no history.
- **The party is not read to make the list.** The other way to fill the list is to
  sync every party nearby and fold it. That shows only facts, but it makes every
  phone in a building hold every party's log before anyone tapped anything.
- **Unsigned, because a signature would not make it true.** A signed beacon proves
  which key said it. To know that the key is a member, a device has to hold the
  party, which is what the point above avoids. So a beacon is taken as a hint, and
  the screens after the tap show the party itself: the invite names the party and
  its owner, and everything in the party is signed.
- **The host announces, a guest stands in.** Twelve phones saying the same thing
  every three seconds is noise, and their people counts differ for a moment after
  each join. A party with no host still has to be findable (ADR-0004 lets a host go
  home), so a guest takes over when the beacons stop, and stops again when it hears
  someone else.
- **Every beacon carries the sender's clock.** Gossip drops a message it has carried
  before, and a party says the same thing every three seconds. Without the clock the
  second beacon never arrives and the party is forgotten while it plays. A test holds
  this.

## What it costs

- **A device on the network can lie.** It can show a party that does not exist, or a
  real one under another name, host or track. It can say a party is over, which hides
  it until that party's next beacon. It can keep real parties off the list by filling
  the 32 places. It cannot change a party, cannot make a joiner land in another party
  than the invite says, and cannot grow the list.
- **What a beacon says is cut to fit a screen**, and a cover that is not on Spotify's
  image host is left out, so a beacon cannot make a phone load an address of the
  sender's choosing. A party whose covers come from somewhere else shows none in the
  list.
- **Every party on the network is open to everyone on it.** The beacon carries the
  invite. That matches the product (the people in the room are the party), but a
  private party needs a rule that says "do not announce", and there is none yet.
- **A party whose last member's phone dies stays listed for fifteen seconds**, and a
  party whose host's phone dies is unlisted for a moment on a device that heard only
  the host: up to nine seconds of silence before a guest stands in, against fifteen
  of memory. The margin is small on purpose; the timing is one setting.
- **"Nearby" is "on this Wi-Fi".** mDNS does not cross networks, and nothing measures
  distance. Bluetooth would, and is not built.
- **A beacon has to fit in one gossip message**, 4096 bytes. Texts are cut before
  they are sent, and a beacon that is still too long goes without its track. A device
  with a changed app can send what it likes, so the same cuts are made on what is
  heard.
