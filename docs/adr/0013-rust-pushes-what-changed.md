---
status: accepted
---

# Rust pushes what changed, through a call that sleeps

ADR-0003 let the app poll: every 300 ms JavaScript read a counter and fetched the view
when it had moved. That cost a wake-up three times a second while nothing happened, showed a
change up to 300 ms late, and stopped when JavaScript stopped. This replaces that one
decision of ADR-0003. The rest of it stands.

`something changes → pulse → pump → event → store → screens`

- **Pulse** (`fissa-node/src/pulse.rs`). One count for the whole device. It beats when an
  entry reaches the party, at a sign-in, when a party nearby comes or goes, and when the
  player stops.
- **Pump.** One native thread for each kind of news sits in `fissa_next(what, wait_ms)`.
  The call sleeps in Rust until there is something newer than it last gave out, and
  returns it as JSON. The thread sends it to JavaScript as an Expo event.
- **Store** (`apps/native/src/lib/party.ts`). `useParty()` as before. It takes in what is
  pushed and drops a view that is older than the one it has.

## Decisions

- **State is pushed, not events.** An answer is the whole view. What a screen missed, the
  next answer says too, so nothing has to be replayed, counted or put in order.
- **Two kinds of news.** The `view` is everything a screen shows. The `glance` is the
  party in one look, for outside the app: a Live Activity or a notification. It changes
  with the song and not with every vote. The view's pump rests while the app is off the
  screen. The glance's goes on.
- **Time is a change like any other.** A track runs out, a spot comes back, a shield
  ends, with nobody doing anything. One task for each party sleeps until the next such
  moment and beats the pulse (`app/clock.rs`). While the app polled nobody noticed that
  the counter did not move for these: a quiet party showed an old state.
- **The first change goes out at once, the rest at most every 50 ms.** A device that
  joins takes in hundreds of entries. A screen needs the end of that.
- **A member's own action is read back at once.** After an action the store reads the
  view itself and does not wait for the push.

## Why a sleeping call and not a callback

- To JavaScript both are the same: an event arrives. They differ in who owns the thread.
- A callback from Rust needs a function pointer that stays alive, a rule for when it
  dies, and a Rust thread that enters the Java machine. `fissa_radio_next` already works
  the other way around (ADR-0010) and needs none of it.
- `sendEvent` of Expo may be called from any thread: on both platforms it schedules onto
  JavaScript's own. Read in the installed source of SDK 58.
- UniFFI or a JSI module of our own would replace the whole door for the same result.

## What it costs

- **Two threads that sleep**, next to the radio's.
- **A contract no compiler checks**, like the rest of the door: the names `view` and
  `glance`, and the JNI twin that a release build must keep.
- **A new rule that depends on the clock has to be named in `clock.rs`.** Forget it, and
  a screen shows that change only with the next one.

Some timers stay: the countdowns on the screen, the beacon to phones nearby (ADR-0005), the
sign of life on a link (ADR-0015), and asking Spotify what it plays, which has no push.
