---
status: accepted
---

# The party goes on in the background, and the phones keep each other awake

A party is phones in pockets. Until now the app stopped its Bluetooth and its search for
other devices when it left the screen, and iOS stopped the rest of it a moment later. The
two systems allow different things, so there are two answers.

## Android: a foreground service

While a phone is in a party, a service of the type `connectedDevice` runs, with a
notification that says what plays and lets its owner leave. The node, Bluetooth and the
search go on with the screen off. The service is driven by the glance (ADR-0013), in
Kotlin: it needs no JavaScript.

## iPhone: other phones, and a Live Activity

iOS has no such service. It suspends an app that is off the screen, and gives it about ten
seconds for a Bluetooth event. So:

- **A link says something every four seconds**, also when there is nothing to say
  (`speaks_every` in `link.rs`). For an app with the Bluetooth background modes, each
  time is a reason for iOS to wake it. Two locked iPhones answer each other.
- **A link stays when both phones are on one Wi-Fi.** Links used to end then, because
  the network is faster. But the network does not wake an iPhone, and a link does. A
  phone keeps up to four links, and an entry that arrives twice counts once.
- **A Live Activity runs while a phone is in a party.** On iOS 26 and later an app that
  has one keeps the Bluetooth privileges it has on the screen (Apple's Core Bluetooth
  documentation). Without it, a search in the background does not find a phone whose
  service it cannot name in full, and ours cannot (ADR-0010). It also shows the party on
  the lock screen, and what it shows of the time runs by itself.
- **A player that is away hands its speaker three tracks ahead** (ADR-0014), so the
  music survives when all of this fails. A notification says so before it runs out.

## The Spotify sign-in is kept good in Rust

An access token lasts an hour, and JavaScript renewed it with a timer. A player in a
pocket has no JavaScript to count on. The node renews it now (`app/sign_in.rs`). The
tokens still live in the phone's secure storage, which only the app reaches: the glance
says when they changed, and the app stores them. They are stored so that they can be read
while the phone is locked, once it was unlocked after a restart.

If the process ends between the renewal and the moment the app stored the new refresh
token, the member has to sign in again. That is a moment of milliseconds.

## What was not done

- **Silent audio to stay alive.** Apple rejects apps for it (App Review 2.5.4), and it
  would be a lie about what the app does.
- **Push notifications.** They wake an app well, and need a server.

## What it costs, and what nobody has seen yet

- Battery: a phone in a party does not sleep as deep as one that is not.
- **The largest open question: whether bytes on a link wake a suspended app at all.** A
  link is an L2CAP channel (ADR-0010). Apple's guide promises to wake an app for Core
  Bluetooth's delegate calls: a connection, a read, a write, a subscription. It says
  nothing about the streams of a channel. If two locked iPhones show that it does not,
  the sign of life has to go over a characteristic with notifications, next to the one
  that names the PSM. That is a change in `Radio.swift` and `Radio.kt`. Not built.
- **iOS decides.** How often it wakes an app, and for how long it lets a room of locked
  iPhones keep each other awake, is written down nowhere. Nothing of this has run on two
  real phones. The checks are in `docs/steering/QA.md`.
- A party of iPhones that all sleep shares nothing until one wakes. Nothing is lost: what
  a phone holds it still holds, and the others get it when they next meet.
