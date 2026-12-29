---
status: accepted
---

# A protocol number says which apps can be at one party

After the first release there are phones with different versions of the app in one
room. Until now nothing told them apart. Two versions that do not understand each
other would sync what they could and each show a party of its own, and a member
would not know why theirs looks wrong.

`fissa-core` now has one number, `PROTOCOL` (`wire.rs`). It starts at 1. Two apps can
be at one party when their numbers are equal. A device that meets a party with
another number does not join it, and says who has to update.

## Decisions

- **The number is in the invite.** An invite is `fissa`, the number, a dash, and then
  what that protocol needs: today the party's topic and its starter's key. The `1` in
  `fissa1-…` was a mark for the format. It is the protocol number now, so the invites
  of today read as protocol 1 and nothing changes on the wire.
- **An app reads the number first, and reads on only when it is its own.** A higher
  number is refused as `party-is-newer`: this member has to update. A lower one as
  `party-is-older`: the members of that party have to. What follows the number is not
  looked at, so a later protocol is free to shape it. A text without a number is not
  an invite (`bad-invite`), as before.
- **A beacon carries the number because it carries the invite.** There is no second
  place for it that could say something else. A beacon without a number is a beacon
  without an invite and is dropped, as before. No released app ever sent one, so
  there is no path for it.
- **The lobby is the same for every number.** The network id (`fissa/1`) and the
  lobby's topic do not follow the protocol number. A test holds the topic's bytes. A
  device lists a party with another number, marked `newer` or `older`, after the
  parties it can join. The home screen shows the party without a join button and
  says who has to update.
- **Of a beacon with another number a device needs only the invite.** The name, the
  host, the people and the track are shown when they are there. A later protocol may
  add to a beacon or leave something out. It does not rename what is there.
- **The node refuses, not the screen.** `join` gives the error whether the invite
  came from the list, a QR code, a link or a paste. A party the device was in before
  an update that raised the number is left behind when the app starts.
- **A beacon names the device that says it** (`from`). A device that joins from the
  list tells its address book that this device has the party, as it already does for
  the starter named in the invite (ADR-0009). This is not about versions. It is in
  this record because the beacon is cheap to change only before the first release.
- **A track in a beacon says whether it is explicit**, for the same reason. A track
  in a member's log already did.

## When the number goes up

Raise it by one with a change after which an app from before the change cannot take
part:

- It cannot read an entry: a field of an action was renamed, removed or retyped, or
  added without a default.
- It folds another party from the same entries: a rule changed, or a new action or
  field decides the queue, the player, the host or the points.
- It cannot follow the devices around it: p2panda was raised
  ([TECH.md](../steering/TECH.md) pins it exactly), or an invite, an ask (ADR-0008)
  or a link (ADR-0010) changed shape.

Leave it alone when the app from before can do without the change: a new field that
is only shown and has a default, or a new action that an app can skip and still fold
the same queue, player, host and points. `wire::read` tells such a body apart from a
forgery, and the device keeps the entry and passes it on.

The number of the door between the screens and the node (`ABI_VERSION`, ADR-0003) is
another one. It is about the two halves of one app, not about two phones.

## Why

- **A clear no beats a party that is half there.** The fold gives every device the
  same party only when every device runs the same rules. An app that skips what it
  does not know shows another queue or other points, and nobody can tell which phone
  is wrong.
- **Before the join, not after.** The number is in what a device has before it syncs
  anything: the invite. A check after the join would need an entry in the log that
  every version can read for ever.
- **One number, not one per part.** The entries, the rules of the fold, sync, asks
  and links change together with the app. A member can act on one thing only: update.
- **Equal, not "at least".** An app that also speaks the protocol before its own
  would carry two folds. One protocol per app is what can be tested.
- **The sender is needed when the starter went home.** The invite names the starter.
  When that device is gone, a device that joins knows nobody who has the party and
  waits for discovery, which visits the devices that left the room first. A test
  with eight of them did not have the queue after 30 seconds. With the sender named
  it has it at once.

## What it costs

- **One update splits a room.** A member who updated cannot join a party of members
  who did not, and the other way round, until all have the same number. Raise it
  rarely, and not in a release that does not need it.
- **A member who updates during a party is out of it.** The app starts outside the
  party and lists it as older. Their tracks stay in its queue.
- **The number is a promise, not a lock.** Nobody signs it. A changed app can write
  any number in an invite or a beacon and can sync a party whatever its number. The
  entries do not carry it.
- **The start of an invite is fixed for good**: `fissa`, digits, a dash. The app's
  pattern for finding an invite in a scanned or pasted text takes any number, and
  after it at least 16 letters, digits, dashes or underscores. A later protocol
  keeps to that, or an app of today calls its invite "not a Fissa invite". The
  site's join page takes any number too. It still wants today's shape after it, and
  changes with the first protocol that has another.
- **A device on the network can name any device as the sender of a beacon.** The
  device that joins then asks that one first. A connection only succeeds with the
  holder of the key, and a device without the party has nothing to give, so it costs
  a moment.
- **The refusal has not met a real second version.** The tests make up invites and
  beacons with the number one higher and one lower.
