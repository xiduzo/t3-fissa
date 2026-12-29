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
crates/fissa-mobile      the door: one string-in, string-out call, and a link's bytes (C ABI, JNI)
crates/fissa-node        App, sync between devices, the player loop, the Spotify client
crates/fissa-core        the party model: operations in, one state out, no I/O
```

Dependencies point down only. Decisions are recorded in `docs/adr`:

- [ADR-0002](../adr/0002-the-party-is-a-fold-over-member-logs.md): the party is a fold
  over signed member logs.
- [ADR-0003](../adr/0003-the-app-talks-to-the-node-in-strings.md): the app talks to the
  node in strings, and polls.
- [ADR-0010](../adr/0010-a-links-bytes-cross-the-door-as-bytes.md): the bytes of a
  link between two phones cross the door as bytes.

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
  and `tracks` to `items` in playlist answers, and capped a search at 10 results.
  In December 2026 it split the API in two tiers with a specification each.
  **Business** (this app) still sends `product` on `/me` and `linked_from` on a
  track. **Personal** sends neither, so the client treats a missing `product` as
  unknown, and a relinked track it cannot recognise is started by hand at the end
  of the one before. Compare the calls with
  [both specifications](https://developer.spotify.com/reference/web-api/open-api-schema-business.yaml)
  and read the changelog before a release, and again when a call that worked
  starts to fail. Last compared: 29 December 2026.
- **Every read names the account's market.** `market=from_token` makes Spotify say
  whether the account can play a track (`is_playable`) and name the track that was
  asked for when it plays another recording (`linked_from`). Without it Spotify
  does neither. Search, playlists and top tracks leave out what cannot be played.
- **A Spotify sign-in ends, and only Spotify says when.** A refresh token lasts
  180 days from the sign-in and a refresh does not extend it. `invalid_grant` on a
  refresh is the one answer that means "sign in again": the app then deletes its
  tokens. Anything else (no network, 429, 5xx, `invalid_client`) keeps them and
  tries again. Spotify replaces the refresh token on a refresh, so refreshes run
  one at a time and read the kept tokens when they start, never a copy from
  earlier (`apps/native/src/lib/spotify.ts`).
- **Spotify's Developer Policy decides parts of the UI.** Cover art is shown whole,
  with corners of 4 (8 on a large screen), nothing on top of it and no blur: the
  `Cover` component takes no radius for that reason. Where covers and titles show,
  Spotify's logo and a link back to the track show too (`SpotifyLink`). Nothing in
  the app uses Spotify's green, its fonts or a name that starts with "Spot". The
  policy also forbids games, selling anything in an app that plays music, and apps
  for venues. Read [the policy](https://developer.spotify.com/policy) and
  [the design guidelines](https://developer.spotify.com/documentation/design)
  before adding a feature that shows or plays Spotify content.
- **No Spotify content goes into an AI coding tool.** Spotify's Developer Terms
  (for existing apps from 7 January 2027) allow its documentation and API shapes
  there, and nothing else: no titles, covers, playlists or account data. Test with
  made-up songs (the gallery, the stand-in in the tests), not with screenshots of
  a signed-in account.
- **A track in Spotify's own queue cannot be taken out.** The player puts one track
  there at a time and writes it down first
  ([ADR-0007](../adr/0007-the-next-track-is-lined-up-in-the-players-log.md)). Do not
  start a track that may be in that queue: it plays twice.
