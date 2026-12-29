# Fissa QA Standards

> Refine this document as the test strategy evolves — do not regenerate from scratch.

Last updated: 2026-12-28 (version 5)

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
- **Node tests wait, they do not sleep.** Use `eventually(...)`: poll until true, fail after a limit.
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
- The room finder (ADR-0009) is native code no test runs. On an iOS simulator, `dns-sd -B _fissa._udp` on the Mac must list the app while it is open and lose it when it goes to the background. To see it find others, announce a made-up device on the Mac (`dns-sd -R test _fissa._udp local 4444 id=<64 hex digits>`). On two real phones on one Wi-Fi, with at least one iPhone: a party hosted on one shows up on the other's home screen within ten seconds.
- The QR scanner needs a camera, so a real phone: scan the code on the invite screen of another phone, and scan a code that is not an invite.
- After a change to the player loop, check the line-up on a real Spotify device (ADR-0007): the next track starts by itself and is not restarted; it plays once after a skip in the last 20 seconds; a pause in Spotify in those seconds holds the party; with the phone locked the next track still starts.

## Known gaps

- Spotify's specification for Business apps lists `product` on `/me` (the Premium note) and `linked_from` on a track (how the player knows a relinked track is the one it lined up). No real answer has been looked at. Look at one on the first run with a real account, without pasting it into an AI tool.
- The token handling in `apps/native/src/lib/spotify.ts` has no automated test. Check by hand: sign in to search, choose a speaker, and see that the music still plays after the first refresh (within the hour); take the app's access away under Apps in the Spotify account and see that the app asks to sign in again.
- Spotify's rules for showing its content are met where a song plays and on a song's sheet. Still open: search results, the recap and the pick-a-song screens show covers and titles without a link back to Spotify; the link always says "Open Spotify" and does not change to "Get Spotify free" on a phone without the Spotify app; an explicit badge is not shown (South Korea requires one).
- Spotify's Developer Terms ask for an end-user agreement with five fixed points, and for the privacy policy to be shown before sign-up. The site has the privacy page. The app does not link it and there is no agreement.
- No automated test drives the screens.
- Nothing has run on a real phone yet.

<!-- MANUAL ADDITIONS START -->
<!-- MANUAL ADDITIONS END -->
