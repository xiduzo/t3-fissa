---
status: accepted
amends: 0002, 0006
---

# The next track is lined up in the player's log, then handed to the speaker

A player whose app may be stopped soon lines up three tracks at once, and the party
keeps a list of line-ups: see
[ADR-0014](0014-an-away-player-hands-three-tracks-ahead.md). What is said here about
one line-up holds for each of them.

The player used to start every track itself, at the moment the one before it ended.
A phone that missed that moment (asleep, no network for a few seconds) left the room
silent. Spotify has a queue of its own: a track added to it plays when the current
one ends, with no phone needed. So the player now hands the next track over early.

About 20 seconds before a track ends, the player **lines up** the head of the queue:

1. It looks at its speaker. Only a speaker that plays the track the party says is
   playing gets the next one. A speaker that is silent, paused or on something else
   would keep the track in its queue for later.
2. It writes `TrackLinedUp { track, term, duration_ms }` to its own log.
3. It adds the track to the speaker's own queue.

When the track is over, the player does not start the next one. It **follows** its
speaker: it looks at what the speaker plays and records the lined-up track as started
when the speaker is on it. `TrackStarted` has a new field, `progress_ms`: how far in
the speaker was when the player wrote it down. The play counts from that much earlier.

## The rules

**In the fold**

- A line-up counts only from the holder of its term, like a play. The first one after
  the last play stands, and later ones before the next play count for nothing. Any
  play ends it.
- The lined-up track is the head of the queue, ahead of tracks that cut the line and
  winners of duels. Votes after the line-up change its score and not its place.
- A line-up counts only while its author is the player. A new player has another
  speaker, with nothing in its queue: for it the queue is in its usual order.
- A lined-up track that leaves the queue (taken back by its owner or the host, its
  owner removed or gone home with their tracks) stays out of the queue. The line-up is
  still there, marked as no longer standing, because the speaker still has the track.
- The party is not over while a line-up stands, whatever the ending says.

**For the player**

- The line-up waits for a duel: an open duel is closed first, and a duel that is due
  opens first if it still fits. Once a track is lined up no duel opens until it plays.
- A lined-up track is not dropped, however far its score falls.
- Nothing can be bought for a lined-up track (`lined-up`): it plays next as it is. A
  track that cuts the line after the line-up plays second.
- With less than 3 seconds left there is no line-up. A track shorter than 20 seconds
  is lined up from its start. A track added in the last seconds is lined up at once.
- A track is lined up only if it may start when the current one ends: not after a
  wind-down's time, not after the last track. A track that is lined up plays even if
  the host then lets the wind-down run out. Ending the party now still stops the
  music.

**At the end of the track**, with a track lined up, the player looks at its speaker:

| The speaker                                          | The player                          |
| ---------------------------------------------------- | ----------------------------------- |
| is on the lined-up track                              | records it, with how far in it is   |
| plays the track before, or anything else              | waits and looks again               |
| rests in the middle of the track before               | waits: a listener paused it         |
| is silent, 3 seconds after the track ended            | starts the track itself, as before  |
| is silent, and the whole track would be over by now   | records it as played from the end   |
| refused the hand-over (known only to this run)        | starts the track itself, as before  |

- **A skip** by the host tells the speaker to skip to the next track in its queue,
  once, and then follows it. Starting the track would leave a second copy in the
  speaker's queue.
- **A lined-up track that was taken out** is replaced by the head of the queue once
  the speaker is on it, and not before, for the same reason.
- **Another member takes over** only after the lined-up track would be through, plus
  the usual 15 seconds: until then the first player's speaker may be playing it.

## Why

- **In the log, and before the speaker is asked.** The speaker's queue cannot be read
  back cheaply or undone, so the party has to remember what it put there. Memory in
  the player loop would be lost when the app restarts, and the loop would hand the
  track over again: it would play twice. With the line-up in the log, a restarted loop
  finds it and only follows. Written first, a crash between the two steps leaves a
  line-up the speaker never got, and that case is the "silent speaker" row above.
  Written after, the same crash leaves a track in the speaker's queue that nobody
  knows of.
- **In the log, so that every device agrees.** Between the line-up and the start, the
  speaker and the votes can disagree. Every device has to show the track the speaker
  will play. That needs an operation, and it has to fold in any order: it is ordered
  with the plays, by term and position in the player's log.
- **The party follows the speaker.** After a hand-over, anything the player starts by
  hand leaves the lined-up track in the speaker's queue, to play a second time. So the
  player waits for as long as the speaker makes a sound, and starts a track only on a
  silent one, whose queue is empty.
- **The player's clock stays the party's clock.** The speaker's position is only read
  at the end of a track, to learn when the next one really started.

## What it costs

- **The choice is fixed up to 20 seconds early.** A late vote does not change what
  plays next. Screens can show which track is fixed (`linedUp`).
- **A track taken out in those seconds is heard for a moment.** The speaker moves on
  to it before the player can replace it. A second or two, more when Spotify is slow
  to report.
- **A pause on the speaker is followed only around a line-up.** Before, the party
  started the next track on its own clock whatever the listener did, and it still does
  when nothing is lined up.
- **A take-over waits a track longer.** If the first player's speaker died with its
  phone, the room is silent for the length of the lined-up track plus 15 seconds,
  where it was 15 seconds. And the new player plays the queue in its usual order, so a
  track the first speaker played unrecorded can play again.
- **A track can be recorded that nobody heard.** A phone that slept through the whole
  lined-up track records it as played. If its speaker was dead too, that is wrong.
- **Ending the party now leaves the track in the speaker's queue.** The player pauses.
  Whoever presses play in Spotify afterwards hears it.
- **More requests to Spotify.** One look before a line-up, one or more at the end of
  each track.
- **Older apps do not read a line-up.** For up to 20 seconds they can show another
  next track than the one that plays. They read `TrackStarted` as before and take the
  time it was written for the start, which is a second or two late.
- **What Spotify does is assumed, not tested.** The stand-in speaker keeps time the way
  the Web API reference says Spotify does. `QA.md` says what to check on a real device.
