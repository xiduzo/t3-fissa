# Fissa Technical Guidelines

Last updated: 2026-12-28. This describes the rebuild (version 5). Version 4, with its
server, lives on `main`.

## Stack

| Layer           | Technology                                         | Version           |
| --------------- | -------------------------------------------------- | ----------------- |
| App             | Expo (React Native, new architecture)              | SDK 58, RN 0.88   |
| App language    | TypeScript                                         | ~6.0 (Expo's pin) |
| Routing         | Expo Router, typed routes                          | 58                |
| Node language   | Rust                                               | 1.101 (pinned)    |
| Sync            | p2panda (`core`, `net`, `sync`, `store`, `stream`) | =0.8.3            |
| Transport       | iroh (QUIC), found by mDNS, no relay               | via p2panda-net   |
| Music           | Spotify Web API, PKCE sign-in                      | —                 |
| Package manager | Bun workspaces, hoisted linker                     | 1.5               |
| CI              | GitHub Actions running `scripts/gates.sh`          | —                 |

There is no server, no database of ours and no account system.

## Architecture

```
apps/native              screens; asks the node for a view, tells it what the member did
  modules/fissa-node     Expo module: Swift and Kotlin shims plus the typed wrapper
crates/fissa-mobile      the door: one string-in, string-out call (C ABI, JNI)
crates/fissa-node        App, sync between devices, the player loop, the Spotify client
crates/fissa-core        the party model: operations in, one state out, no I/O
```

Dependencies point down only. Decisions are recorded in `docs/adr`:

- [ADR-0002](../adr/0002-the-party-is-a-fold-over-member-logs.md): the party is a fold
  over signed member logs.
- [ADR-0003](../adr/0003-the-app-talks-to-the-node-in-strings.md): the app talks to the
  node in strings, and polls.

## Rules

- **Behaviour lives in Rust.** A rule about the party goes in `fissa-core`. Anything
  that needs the network, the store or Spotify goes in `fissa-node`. The app shows
  the view and sends actions; it decides nothing about the party.
- **`fissa-core` stays pure.** No I/O, no clock, no randomness: the caller passes
  the time in. It must keep building for `wasm32-unknown-unknown`.
- **The fold must not care about order.** Any new operation needs a test that folds
  it in every arrival order.
- **Bytes are the trust boundary.** A received entry goes through `wire::read`,
  which checks the signature. Never build an `Op` from a decoded header any other
  way.
- **p2panda is pinned exactly.** Devices on different versions may not sync. Raise
  all its crates together, on purpose.
- **Changing the wire format, or an operation's name on the bridge, is a breaking
  change.** Old apps in the room stop understanding new ones. Add; do not rename.
- **Standalone crates.** No cargo workspace: each crate has its own lockfile and
  `target`. Run cargo from inside the crate.
- **No secrets in the repository.** The Spotify client id is public by design
  (PKCE has no client secret).
- **Spotify is the only music source.** There is no abstraction for other providers.
- **The Spotify client is our own.** `crates/fissa-node/src/spotify.rs` calls the
  thirteen endpoints the party needs and turns each refusal into an error the
  player acts on. `rspotify` was looked at in December 2026 and not taken: it is in
  maintenance mode, it wants to hold the token, and it covers a hundred endpoints
  we do not call.

## Checks

`bun run gates` runs everything CI runs: format, clippy with warnings as errors and
tests for the three crates, the WebAssembly build of `fissa-core`, `tsc`, and
`expo-doctor`. A change is not done until it passes.

One test talks to the real Spotify and is not part of the gates:
`cd crates/fissa-node && cargo test -- --ignored`. Run it after touching TLS.

## Building for a phone

```sh
rustup target add aarch64-apple-ios aarch64-apple-ios-sim   # iOS
rustup target add aarch64-linux-android                      # Android, plus an NDK
cd apps/native
bunx expo prebuild        # generates ios/ and android/, which are not checked in
bun run ios               # or: bun run android
```

The native build compiles `crates/fissa-mobile` itself. Nothing binary is checked in.

## Known Pain Points

- **Bun installs optional peer dependencies at their newest version.** A
  `react-native-worklets` newer than the Expo SDK expects breaks the iOS build. Add
  native packages with `bunx expo install`, which picks the SDK's version.
- **Spotify's playback state lags.** What the Web API reports can trail the speaker
  by seconds. Test player changes against a real Spotify device, not only the
  stand-in.
- **Spotify changes its Web API, and says so only in its changelog.** In February
  2026 it moved `GET /playlists/{id}/tracks` to `/items`, renamed `track` to `item`
  and `tracks` to `items` in playlist answers, capped a search at 10 results, and
  took `product` out of `/me` and `linked_from` out of a track for some apps. The
  client reads both names and treats a missing `product` as unknown. Read
  [the changelog](https://developer.spotify.com/documentation/web-api/references/changes/february-2026)
  before a release, and again when a call that worked starts to fail.
- **A track in Spotify's own queue cannot be taken out.** The player puts one track
  there at a time and writes it down first
  ([ADR-0007](../adr/0007-the-next-track-is-lined-up-in-the-players-log.md)). Do not
  start a track that may be in that queue: it plays twice.
