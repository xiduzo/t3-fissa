---
status: accepted
amends: 0006, 0007
---

# A player that is away hands three tracks ahead

An iPhone that plays the party's music is suspended by iOS soon after its owner
leaves the app. The speaker plays on: Spotify is another app, or another device. But
the player gave it one next track at most, in the last 20 seconds of the one before
([ADR-0007](0007-the-next-track-is-lined-up-in-the-players-log.md)), so the room went
silent after one song.

Now the app tells the player that the system may stop it soon. The player is then
**away**, and hands its speaker the next three tracks at once (`HAND_AHEAD`). It
writes one `TrackLinedUp` for each, before it asks the speaker, as it did for one.
When the device wakes, it writes down what played.

Android keeps the app running with a service, so a player there is never away.

## The rules

**In the fold**

- The party holds a list of line-ups, in the order the player wrote them. All of them
  are at the head of the queue in that order. Each is fixed as the single one was: it
  is not dropped, not passed by a track that cuts the line, not put up for a duel, and
  nothing can be bought for it.
- A play takes off the list everything up to and including the track that started.
  The rest stays, also when the player started that track by hand, because a start
  does not empty the speaker's queue. A track that was not lined up is only started
  when the speaker has come to the end of its queue or fell silent, so such a play
  takes everything off.
- A track the speaker still holds is not lined up a second time.
- Only the line-ups of the current player count, as before.
- The party is not over while a line-up stands. That ends 15 seconds after the speaker
  is through everything it holds: a player that never wakes does not keep the party
  going for ever.

**For the player**

- **Away**, it lines up one track after the other until its speaker holds three, while
  the speaker plays what the party says is playing. It tops them up when it is awake
  for a moment after a track. A track that was taken out still counts as held. The
  3 seconds at the end of a track in which nothing is lined up stay.
- **Not away**, it lines up one track in the last 20 seconds, when its speaker holds
  nothing. A player that comes back does not take back what it handed over: it cannot.
- A track is handed over only if it may start when everything before it is through.
  With "last track" said, one is lined up and no more.
- **A duel does not hold it up.** A player that goes away closes an open duel at once,
  with the picks it has, and opens none. The speaker needs the tracks now, and nobody
  may be awake when the vote ends. While the speaker holds tracks no duel opens, so a
  duel that is due comes after them.
- After a track the speaker refused, nothing more is handed over until that one had
  its turn. What came behind it would play too early.

**When the device wakes**

The player looks at its speaker and writes down one track at a time. It asks again
after each, until the party is where the speaker is.

| The speaker                                       | The player                             |
| ------------------------------------------------- | -------------------------------------- |
| is on the second or third track it holds          | records the ones before it, in order, then that one |
| is silent, and a track had the time to be through | records that track, then asks again    |
| plays something else, which began after that time | the same: Spotify went on by itself    |
| is silent, and a track did not have the time      | starts that track itself               |
| is on a track that was taken out, more behind it  | tells the speaker to skip to the next  |
| is on a track that was taken out, the last it holds | starts the head of the queue, or stops the music |

- `progress_ms` says how long ago each track started, so a track that went by started
  when the one before it ended. When a listener skipped ahead in Spotify the times
  move back, so that every track that went by is over before the one that plays.
- Votes are counted by round and not by time, so rounds, scores and points come out as
  if the player had been awake. A test compares the two.
- **A track that was taken out is not recorded**, also when the speaker played all of
  it. An awake player passes it over within a second or two, and the party does not
  count it. Its owner should not earn or lose by whether a phone slept. The track after
  it is recorded from when it really started.

**For the others**

- Nobody takes over until the speaker is through what plays and everything it holds,
  plus the usual 15 seconds.
- `Party::music_until` says until when there is music with no help of the player's
  device. It looks past the end of the last recorded play, because a player that
  sleeps records nothing.

## Why

- **Three.** It is about ten minutes: long enough to answer a message or look
  something up, short enough that the queue still means something. More would make the
  party a playlist. It is one constant.
- **Only when away.** Every track handed over is a track the votes no longer move. A
  player whose app is on the screen has no reason to pay for that.
- **One line-up for each track, not a list in one operation.** It keeps the operation
  as it was, and a crash or a refusal between two tracks loses one and not all.
- **No new protocol number.** This changes how the party folds, which is a reason to
  raise it ([ADR-0011](0011-a-protocol-number-says-which-apps-can-be-at-one-party.md)).
  But no app with protocol 1 has been released, so 1 is still being written.

## What it costs

- **Up to three tracks are fixed.** Votes, cuts and boosts work behind them. When the
  owner of the player's phone looks at another app for a moment, the next three tracks
  are fixed for everyone until they have played.
- **A skip is not obeyed while the player sleeps.** The host's skip is in the log and
  the track's owner has lost the points for it, but the speaker plays the track to its end. The player acts on
  the skip when it wakes, if the speaker is still on that track. The same goes for
  "end the party now": the speaker plays what it holds until the player wakes, or
  someone stops it in Spotify.
- **"Last track" and a wind-down come after what was handed over.** Up to three more
  tracks can play after the host said it.
- **A track that was taken out plays in full** when nobody is awake to pass it over.
- **A duel can end early**, when the player's owner leaves the app during the vote. A
  duel that a member bought for a track is lost when that track is handed over first.
- **While the player sleeps the party's record is behind.** The other devices
  work out what is heard from the lengths of the fixed tracks (`Party::on_air`) and show
  that. A pause in Spotify in that time makes what they show wrong until the player wakes.
- **Points are as recorded.** A member who wants to spend what a track earned them has
  to wait until the player wakes, and so does every spend.
- **After three tracks the music stops**, if the device did not wake in time. Then
  another member who can play takes over after 15 seconds. The new player does not
  know what the first speaker played and starts with the same tracks again. That was
  so for one track (ADR-0007) and is so for three now.
- **A long sleep can be recorded wrong.** If the speaker was dead, tracks nobody heard
  are recorded as played, up to three.
- **What Spotify does with three tracks in its queue is assumed, not tested.** The
  tests use a stand-in speaker that keeps the order it was given.
