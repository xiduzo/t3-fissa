# Fissa QA Standards

> Refine this document as the test strategy evolves — do not regenerate from scratch.

Last updated: 2026-12-29 (version 5)

## Test Strategy

The rules of the party live in Rust and are tested there. The screens are checked by the type-checker and by eye.

| Level | What | Tool | Purpose |
| ----- | ---- | ---- | ------- |
| Unit | `crates/fissa-core` | `cargo test` | Every rule of the party, with no I/O. Includes tests that fold every arrival order of a set of operations and expect one result. |
| Integration | `crates/fissa-node` | `cargo test`, `wiremock` | Two or more real nodes on this machine syncing a party; the Spotify client against a stand-in server; the player loop against a stand-in speaker that keeps time. |
| Contract | `crates/fissa-mobile` | `cargo test` | The JSON operations the app calls, through the same door the app uses. |
| Types | `apps/native` | `tsc`, `expo-doctor` | The screens agree with the contract in `modules/fissa-node/index.ts`. |
| Devices | iOS simulator, Android emulator, phones | By hand | See below. Not automated. |

## What must be tested

- **A rule of the party has a test in `fissa-core`.** One behaviour per test, named as a sentence (`a_host_hands_over_and_then_has_no_say`).
- **A rule must not depend on arrival order.** A new kind of operation is added to a permutation test.
- **A new operation of the app has a line in the `fissa-mobile` test** and an entry in `index.ts`.
- **A bug fix comes with a test that fails without it.**
- **Screens are not unit-tested.** Run them.

## Patterns

- **No mocks of our own code.** Stand-ins exist only at the edges: Spotify (`wiremock`, or the `Speaker` trait in tests) and the clock (operations with a chosen time).
- **Node tests wait, they do not sleep.** Use `eventually(...)`: it waits for the next change until one is right, and fails after a limit.
- **A test that fails once is a bug.** Run it 20 times before calling it flaky; find the cause.
- **Lints are errors.** Clippy runs with `-D warnings` and the pedantic set; a function over 100 lines is refused.

## Definition of Done

- [ ] `scripts/gates.sh` passes (format, lints, tests of the three crates, the WebAssembly check of the core, type-check, `expo-doctor`). CI runs the same script.
- [ ] A change to a rule has a test, and `CONTEXT.md` still says what the code does.
- [ ] A decision that is hard to reverse has an ADR in `docs/adr/`.
- [ ] A change to a screen was looked at on a simulator or a phone.

## Commands

```bash
scripts/gates.sh                                   # everything CI runs
cd crates/fissa-core && cargo test                 # the rules
cd crates/fissa-node && cargo test                 # nodes, Spotify client, player loop
cd crates/fissa-node && cargo test -- --ignored    # one real HTTPS call to Spotify
cd crates/fissa-node && cargo run --example party -- host "Kitchen"   # a second device for trying the app against
```

## Checking on devices

- An iOS simulator and the Mac find each other over the local network; the Android emulator cannot (its network is private), so it only shows what needs no second device.
- What only real phones can show: Spotify sign-in and playback on a Premium account, discovery between phones on real Wi-Fi, Bluetooth, the app in the background.
- To time the finder without a second phone: `FISSA_MDNS=off cargo run --example party` on the Mac hears nothing by itself. Announce it with the id and port it prints (`dns-sd -R party _fissa._udp local <port> id=<id>`) and it must list the app's party within a few seconds.
- The room finder (ADR-0009) is native code no test runs. On an iOS simulator, `dns-sd -B _fissa._udp` on the Mac must list the app while it is open and lose it within half a minute after it goes to the background. To see it find others, announce a made-up device on the Mac (`dns-sd -R test _fissa._udp local 4444 id=<64 hex digits>`). On two real phones on one Wi-Fi, with at least one iPhone: a party hosted on one shows up on the other's home screen within ten seconds.
- The QR scanner needs a camera, so a real phone: scan the code on the invite screen of another phone, and scan a code that is not an invite.
- A change to a layout is looked at on an iPad simulator too, upright and on its side, 11 inch and 13 inch (`docs/steering/DESIGN.md`, "Layout"). A simulator booted from the command line has no window to turn it in: `scripts/rotate-simulator.m` turns it, and its first lines say how to build it. `scripts/tap-simulator.m` taps, holds, goes home and locks in the same way, so the lock screen, the Dynamic Island and the system's questions can be looked at too. A screen opens at launch with `EXPO_PUBLIC_OPEN`. In the gallery `/gallery?only=sheets&open=light` opens a sheet and `/gallery?only=sheets&push=/invite` puts a screen over it as a tap would, so a modal screen shows as the platform presents it. Take a screenshot of three screens on a phone before and after: a phone must not change.
- After a change to the player loop, check the line-up on a real Spotify device (ADR-0007): the next track starts by itself and is not restarted; it plays once after a skip in the last 20 seconds; a pause in Spotify in those seconds holds the party; with the phone locked the next track still starts.

## Trying the Bluetooth link

The radio (ADR-0010) is native code that no test runs, and a simulator has no Bluetooth. This needs two real phones, Android 10 or newer, each with a build made after `expo prebuild`.

Read the radio's log while you go. iPhone: Console on the Mac, choose the phone, search `subsystem:com.fissa.node`, and switch on Action > Include Info Messages. Android: `adb logcat -s FissaRadio`.

- [ ] Open the app on both phones, in no fissa. Neither asks for Bluetooth yet.
- [ ] Take the phones off each other's network: Wi-Fi off on one of them, in Settings. Bluetooth on, on both.
- [ ] Host a fissa on phone A. Now it asks for Bluetooth: allow it. The log says `radio on`, `announcing <24 hex digits>, psm <number>` and `looking for party <16 hex digits>`.
- [ ] On phone B, scan the code on A's invite screen and allow Bluetooth. B's log says `looking for party` with the same 16 digits, then `saw <tag>`, `opening to ...` and `link 1 opened, dialed`. A's log says `link 1 opened, answered`. Both phones may dial at once: then two links open and one says `closed` a moment later, which is right.
- [ ] Within ten seconds B shows the fissa with its name and two people, and A lists B.
- [ ] The line that shows the link carrying the party is `link 1: 5321 bytes in, 1210 out`. It comes every ten seconds in which the numbers moved. Add a song on B: it shows on A within a second or two, and both logs print the line again with higher numbers. The phones share no network, so those bytes are the sync.
- [ ] Switch Bluetooth off on B. Both logs say `link 1 closed: ... bytes in, ... out`, and B's says `radio off`. Switch it on: `radio on`, and a new link within fifteen seconds.
- [ ] Put both phones on one Wi-Fi. The link stays: it is what wakes a locked iPhone (ADR-0015).
- [ ] Do it for each pair: two iPhones, two Android phones, one of each. With one of each, note which log says `dialed`. Both ways round should work. If only one does, write down which.
- [ ] On a fresh install, refuse Bluetooth. The log says `radio off`, nothing crashes, and the fissa still syncs over Wi-Fi.
- [ ] Once with a release build of Android (R8 renames classes there): host a fissa and see `radio on` in the log. A crash at the first call means a name in `consumer-rules.pro` is wrong.

If a step fails, the last line of the log says how far it got: no `saw` is the announcing or the search, `could not open` is the connection or the PSM, `opened` and then no `bytes` line is the channel itself.

## Trying the party in the background

Nothing here can be seen on a simulator: it has no Bluetooth, and it never suspends an app the way a phone does. It needs two real phones, best three (two iPhones and an Android phone), with a build made after `expo prebuild`. Unplug them and do not run the app from Xcode: a phone that is charging or debugged keeps apps awake. Let each check run for an hour, and write down when it stopped if it did.

- [ ] First of all, because the rest leans on it: two iPhones with Wi-Fi off, linked, both locked for ten minutes. Do the `link 1: ... bytes` lines of both logs go on? If they stop, bytes on a link do not wake iOS, and ADR-0015 says what to build then.
- [ ] iPhone guest, locked, Bluetooth and Wi-Fi on. Add a song on the other phone every five minutes. The Live Activity on the lock screen follows the song that plays. After an hour unlock it: the queue is right at once.
- [ ] The same with Wi-Fi off on the iPhone.
- [ ] The same with an iPhone on iOS 18 or older, where the Live Activity gives no Bluetooth privileges.
- [ ] Two iPhones, both locked, one of them the player. The music goes on past the fourth song. Without the phones waking each other it stops after the current song and the three that were handed over.
- [ ] The iPhone that plays, alone in the fissa, locked. The current song and three more play. The notification comes before the music stops, and a tap on it goes on with the queue. In the recap every song is there, with none twice.
- [ ] "Sync now" on the Live Activity, with the phone locked: the app does not open, and what the activity shows is up to date a moment later. 
- [ ] A fissa of more than eight hours: iOS ends the Live Activity then. A new one starts when the app is opened.
- [ ] Android guest and Android player, screen off. The notification stays and follows the song. "Leave" in it leaves the fissa and takes the notification away.
- [ ] Swipe the Android app away from the recent apps while it plays. The music and the fissa go on.
- [ ] A player in the background for more than an hour: the music goes on past the hour, when the Spotify access token was renewed. Then stop the app, start it again, and see that it is still signed in.
- [ ] Note the battery before and after each hour, next to an hour with the phone in no fissa.

## Known gaps

- Spotify's specification for Business apps lists `product` on `/me` (the Premium note) and `linked_from` on a track (how the player knows a relinked track is the one it lined up). No real answer has been looked at. Look at one on the first run with a real account, without pasting it into an AI tool.
- The node's renewal of a Spotify sign-in is tested against a stand-in, and storing the new tokens (`apps/native/src/lib/spotify.ts`) is not. Check by hand: sign in to search, choose a speaker, and see that the music still plays after the first refresh (within the hour); take the app's access away under Apps in the Spotify account and see that the app asks to sign in again.
- Spotify's logo, its link and the explicit mark were checked by the type-checker only, not on a screen. Look at them in the gallery (`/gallery?only=now,queue,spotify,explicit,song,your,pick,playlists,nearby,recap,duel,legal`). On a real phone: the link says "Open Spotify" with the Spotify app installed and "Get Spotify free" without it, on iOS and on Android, and it changes after the app is installed; a phone set to the region South Korea shows the "19" badge. Both need a build made after `expo prebuild`: the question to the phone is in the native projects. What is still open against Spotify's rules is in TECH.md.
- The terms of use and the privacy policy are written by the maker, not by a lawyer. The app's links to them lead to the website, which is not live. Check after a sign-out that the member's picture is gone for the others in the fissa, and their name too when it came from Spotify: they are then "Someone", and Settings says "Not set". A name typed on the name screen stays.
- Two apps with different protocol numbers have never met (ADR-0011). The tests make up an invite and a beacon with a number one higher and one lower. Before the first release that raises `PROTOCOL`: put a build of the release before it next to the new one, and see that each lists the other's party and says who has to update.
- The tablet layout was looked at on iPad simulators only, with made-up songs. Not looked at: the Mac (the iPad app in a window), an iPad window made small or beside another app, an Android tablet, a duel in the two columns of the Queue tab, and any screen that needs a Spotify sign-in (the speaker list, search results, playlists).
- Deleting a party (ADR-0012) was tested on one machine, with made-up songs. The 30 days were never waited for: the tests start the app with a life of 10 milliseconds. Not checked on a phone: that a leave takes the party out of `fissa.sqlite` and the file next to it (look for a title with `strings` in a simulator's app folder, before and after), and that an app updated from a build before this rule deletes the parties that build left behind at its first start.
- A member who leaves and joins the same party again was tested between two devices on one machine and over a made-up link. Not tried on phones. Do it once on two: add a song, leave, join again from the list. The song must be back as "yours", the other phone must show the member as here again, and a new song from the member must show on the other phone. Then once more with the member out of reach when they leave (Wi-Fi and Bluetooth off): after they join again it takes about two seconds longer before the other phone shows them as here.
- No automated test drives the screens.
- Nothing has run on a real phone yet.
- The radio was compiled and never run: no Bluetooth has carried a link. Not known, until the list above was gone through: whether an iPhone and an Android phone open a channel to each other both ways round, whether Android's filter on a part of a UUID finds an iPhone's announcement on every phone, how long a link takes to come up, and what a long party does to the battery.

<!-- MANUAL ADDITIONS START -->
<!-- MANUAL ADDITIONS END -->
