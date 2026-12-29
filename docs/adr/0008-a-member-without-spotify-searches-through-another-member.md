---
status: accepted
---

# A member without Spotify searches through another member

Adding a track means finding it, and only a device that is signed in to Spotify can
search. A guest should not need a Spotify account to add a song. There is no server to
search for them, so another member's device does it.

A device that is not signed in **asks** the party: a name for the ask, and the query.
A member who is signed in searches Spotify with their own account and **answers**: the
same name, and up to ten tracks in the shape the app already has for a search result.
The asker takes the first answer.

Asks and answers travel as short-lived messages on a channel of the party
(`search/<party>`), like the beacons of
[ADR-0005](0005-parties-are-found-by-unsigned-beacons.md). **Nothing is written to a
log.** The app calls `search` as before, and the node decides: signed in, it searches
itself; not signed in, it asks.

## The rules

- **Every message is signed.** It carries its sender's key and their signature over
  the party and the message. A device answers only a member who is here, and takes an
  answer only from a member who is here. A message for one party cannot be carried
  into another.
- **The host answers at once.** The player waits 0.3 seconds. Every other member waits
  between 0.6 and 1.6 seconds, a time worked out from their key and the ask. Each
  answers only if no answer was heard by then, and checks once more after Spotify
  answered. A device whose own search fails stays silent, and the next one answers.
- **A device answers a member 20 asks in 30 seconds.** Past that it answers "slow
  down" without searching, and the asker gets `search-too-fast`. Every signed-in
  device counts for itself, so the limit holds whoever answers.
- **The asker says its ask again every second**, because a message can be lost. A
  device searches once for an ask, and says its answer again when it hears the ask
  again. It remembers an ask for a minute.
- **The asker gives up after 5 seconds** with `search-unanswered`. With nobody else at
  the party there is nobody to ask, and the answer is `not-signed-in` at once, as
  before.
- **An answer is cut to fit.** A message is at most 4 KB. Names are cut to what a
  screen shows, covers that are not Spotify's are left out, and an answer that is still
  too long goes with fewer tracks. The asker cuts what it hears the same way.

## Why

- **Not in the log.** A search is a question, not something that happened at the
  party. In the log it would be kept by every device for as long as the party lasts,
  be synced to everyone who joins later, and make every keystroke of a guest a signed
  entry. A message that is gone when it is read fits.
- **Signed, where a beacon is not.** A beacon costs the device that hears it nothing.
  An ask costs the member who answers a request to Spotify on their own account, and
  Spotify limits those per account. So a device has to know who asks. The members of a
  party are in its log, and the key that signs their entries can sign an ask.
- **A limit per member, on the answering side.** The signature says who asks, and a
  member can still ask too much: a broken app, or someone who wants the host's account
  limited. The answering device is the one that pays, so it counts.
- **The host first, others in turn.** One device should search for one ask. A fixed
  order needs no agreement between devices. The host is the member most likely to be
  signed in, and the player is signed in by definition. The turns of the others differ,
  so that they do not all search at the same moment when both are away.
- **One `search` for the app.** The screens do not need to know who searched. The door
  keeps its operation, and gets two codes.

## What it costs

- **Every member's device can read every query.** The channel is the party's, and
  messages on it are not encrypted to one member. A member's app does not show the
  searches of others, and a changed app could.
- **The results are the answering member's.** Spotify searches for their account:
  their country's catalogue, their settings.
- **A member can answer with anything.** The asker trusts the first answer from a
  member. A made-up track fails later, when the player cannot find it. Members can
  already add any track id to the queue.
- **Sometimes two devices search for one ask.** When the host's answer takes longer
  than another member's turn, both search. The asker takes the first, and nothing else
  happens.
- **It is slower.** A round over the network before and after the search, and up to
  1.6 seconds more when neither the host nor the player is signed in.
- **Fewer tracks when names are long.** Ten tracks with ordinary names fit in a
  message. Ten with the longest names do not.
- **Nobody signed in, no search.** The asker waits 5 seconds to learn that. A screen
  can tell from the view that nobody plays, and say so earlier.
- **An ask that is said again by someone else is answered again**, from memory for a
  minute and with a new search after that, counted against the member who signed it.
  That needs a device on the party's channel, which could as well join the party.
- **Only search.** Suggestions and playlists are the member's own, and still need
  their own sign-in.
