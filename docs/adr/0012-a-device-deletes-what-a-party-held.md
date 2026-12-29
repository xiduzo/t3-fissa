---
status: accepted
---

# A device deletes what a party held

`leave` took away the file that says which party a device is in, and nothing else.
Every member's log of that party stayed in the store (`fissa.sqlite`) until the app
was removed: the titles and cover addresses of the songs, and the names and picture
addresses of the members. Spotify's Developer Terms say "You may not store Spotify
Content indefinitely", and allow keeping it only for as long as the app needs it.
A phone should also not hold a record of every night its owner was at.

Now a device deletes a party when it has no more use for it.

## Decisions

- **Leaving deletes.** `App::leave` closes the party and then deletes every entry
  the device holds of it (`Node::forget`): each member's log, its own too, and the
  list that ties them to the party's topic. Closing the recap is a leave. Joining
  another party deletes the one before in the same way.
- **A party lasts 30 days after the last thing happened in it** (`KEPT_FOR`). When
  the app starts and the newest entry of the party the device is in is older than
  that, the device leaves the party without a word and deletes it. This is one rule
  for two cases: the recap of a party that ended and was never closed, and a party
  nobody ended and everybody went home from. The recap is the one thing a party is
  kept for ("a night can be kept", VISION.md). A month is long enough to look at a
  night again and save it as a playlist, and it is a limit people know. It is one
  constant.
- **The age is read from the entries.** Each carries its author's clock. An entry
  dated after this device's own clock does not count, so a clock that runs ahead
  cannot keep a party for as long as it is ahead. Of a party the device holds
  nothing of, the day it joined counts.
- **A start of the app cleans up.** Every party in the store that is not the one the
  device is in is deleted: what an app from before this rule left behind, and what
  an app that stopped in the middle of a leave left.
- **The bytes go too.** SQLite marks a deleted row as free and leaves its bytes in
  the file, and in the file of the last writes next to it. After a delete the node
  runs `VACUUM` and `PRAGMA wal_checkpoint(TRUNCATE)`. A test looks for a title in
  the bytes of both files. `p2panda-store` has no call for the two statements, so
  `fissa-node` names `sqlx` itself: the same version and features, no new crate.
  When the store is busy the node tries a few times and gives up. The app tries
  again at every start.
- **The device keeps where its own log ended.** The other devices still hold this
  device's log. A log has one entry at each place, and p2panda drops an entry at a
  place it already has another for. A device that deleted its log, came back and
  wrote from the start would be ignored by everyone who was at the party before. So
  for each party it deletes, the device keeps one line in `fissa.left`: a hash of
  the party's topic, the place of its last entry and that entry's id. The line names
  no party, no member and no song.
- **A device that comes back waits for its own log.** `Node::join` of a party with
  such a line writes nothing, the hello included, until sync has brought the log
  back up to the kept end. Then it goes on from that end. An action in between is
  refused with `not-back-yet` (`Fissa::waits`). The node says hello by itself when
  the wait is over.
- **Entries that left no trace are given up.** A member can leave while out of
  reach: the last entries, the goodbye among them, then never reached anyone, and no
  wait brings them back. When another device has sent all it had of the party (on
  the network or over a link) and the log is still short, the device waits two more
  seconds for a second device and then goes on from what came back. In a party no
  device brings it keeps waiting: the member can look and can leave.

## Considered and not taken

- **Keep the device's own log.** No fork and no wait. It holds the tracks the member
  added and their name and picture, which is what had to go.
- **Keep only the headers of its own log.** Sync compares how long two logs are and
  sends what is missing. With the headers in place nothing is missing, so the bodies
  never come back and the member would not see the tracks they added before.
- **A new key for each stay.** That is another member: other points, and a member
  the host removed could walk back in.
- **p2panda's prune flag.** It tells every device to drop the start of a log. That
  deletes the member's earlier tracks for the whole party, and every device would
  have to read the flag: another protocol.
- **Delete without the files.** Simpler, and no `sqlx` in `Cargo.toml`. The titles
  then stay readable in the files of the phone for an unknown time.

## What it costs

- A party that is kept open for months and stays quiet for 30 days is gone from
  every phone, and its invite leads nowhere.
- A host who leaves when nobody else holds the party has ended it for good.
- The check runs when the app starts. An app that is never closed keeps the party
  until it is.
- Deleting is each device's own. What a member wrote stays on the other phones until
  they leave or the 30 days pass. A sign-out still takes nothing out of a log: the
  member's earlier hello, with the picture from Spotify, is on every phone of the
  party for that long. Spotify's terms give five days.
- One kind of fork is left. Entries that reached only a device that is away when the
  member comes back are given up, and that one device will not take the member's new
  entries. The same happens when the first device that answers has only a part of
  the party and no second one answers within the two seconds.
- The line in `fissa.left` stays for a party the device never joins again.
- The address book is not touched. It keeps the ids and network addresses of the
  devices this one met, in the same store. p2panda can drop the ones it has not
  written about for a time, but it also writes when it tries to reach a device, so
  it is not known that this time runs out for a device that is gone. Not looked
  into further.
