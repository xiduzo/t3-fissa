# Fissa Technical Guidelines

Last updated: 2026-12-29. This describes the rebuild (version 5). Version 4, with its
server, lives on `main`.

## Stack

| Layer           | Technology                                         | Version           |
| --------------- | -------------------------------------------------- | ----------------- |
| App             | Expo (React Native, new architecture)              | SDK 58, RN 0.88   |
| App language    | TypeScript                                         | ~6.0 (Expo's pin) |
| Routing         | Expo Router, typed routes                          | 58                |
| Node language   | Rust                                               | 1.101 (pinned)    |
| Sync            | p2panda (`core`, `net`, `sync`, `store`, `stream`) | =0.8.3            |
| Store           | SQLite, one file on the device (`sqlx`)            | via p2panda-store |
| Transport       | iroh (QUIC), found by mDNS, no relay               | via p2panda-net   |
| Link            | Bluetooth LE, an L2CAP channel between two phones  | Android 10 and up |
| Music           | Spotify Web API, PKCE sign-in                      | —                 |
| Package manager | Bun workspaces, hoisted linker                     | 1.5               |
| CI              | GitHub Actions running `scripts/gates.sh`          | —                 |

There is no server, no database of ours and no account system.

## Architecture

```
apps/native              screens; asks the node for a view, tells it what the member did
  modules/fissa-node     Expo module: Swift and Kotlin shims, the room finder, the radio, the typed wrapper
crates/fissa-mobile      the door: one string-in, string-out call, and a link's bytes (C ABI, JNI)
crates/fissa-node        App, sync between devices, the player loop, the Spotify client
crates/fissa-core        the party model: operations in, one state out, no I/O
```

Dependencies point down only. Decisions are recorded in `docs/adr`:

- [ADR-0002](../adr/0002-the-party-is-a-fold-over-member-logs.md): the party is a fold
  over signed member logs.
- [ADR-0003](../adr/0003-the-app-talks-to-the-node-in-strings.md): the app talks to the
  node in strings.
- [ADR-0010](../adr/0010-a-links-bytes-cross-the-door-as-bytes.md): the bytes of a
  link between two phones cross the door as bytes.
- [ADR-0011](../adr/0011-a-protocol-number-says-which-apps-can-be-at-one-party.md):
  a protocol number says which apps can be at one party.
- [ADR-0012](../adr/0012-a-device-deletes-what-a-party-held.md): a device deletes
  what a party held, and waits for its own log when it comes back.
- [ADR-0013](../adr/0013-rust-pushes-what-changed.md): Rust pushes what changed. The
  app asks for nothing on a timer.
- [ADR-0014](../adr/0014-an-away-player-hands-three-tracks-ahead.md): a player whose
  phone may be stopped hands its speaker three tracks ahead.
- [ADR-0015](../adr/0015-the-party-goes-on-in-the-background.md): the party goes on in
  the background.

## Rules

- **Behaviour lives in Rust.** A rule about the party goes in `fissa-core`. Anything
  that needs the network, the store or Spotify goes in `fissa-node`. The app shows
  the view and sends actions; it decides nothing about the party.
- **`fissa-core` stays pure.** No I/O, no clock, no randomness: the caller passes
  the time in. It must keep building for `wasm32-unknown-unknown`.
- **A rule that depends on the clock is named in `app/clock.rs`.** A view is pushed when
  something changes. What changes by time alone changes silently unless its moment is
  in that list.
- **The fold must not care about order.** Any new operation needs a test that folds
  it in every arrival order.
- **Bytes are the trust boundary.** A received entry goes through `wire::read`,
  which checks the signature. Never build an `Op` from a decoded header any other
  way.
- **p2panda is pinned exactly.** Devices on different versions may not sync. Raise
  all its crates together, on purpose, and raise the protocol number with them.
- **Changing the wire format, or an operation's name on the bridge, is a breaking
  change.** Old apps in the room stop understanding new ones. Add; do not rename.
- **A change that an older app cannot take part in raises `PROTOCOL`**
  (`crates/fissa-core/src/wire.rs`, which says when). Apps with different numbers
  see each other's parties and do not join them. The network id, the lobby's topic
  and the start of an invite (`fissa`, the number, a dash) never change with it.
- **What a party held does not stay on a device.** A leave deletes every entry of
  the party from the store, and so does a start of the app 30 days after the last
  thing happened in it (`KEPT_FOR`, ADR-0012). Keep it so: a new place that holds
  a title, a cover, a name or a picture (a file, a cache, a table) has to be
  emptied by `Node::forget` or not be written. A party is closed before it is
  forgotten (`Fissa::close`), or an entry that is on its way is stored again.
- **A device never starts its own log twice.** After a delete it keeps where the
  log ended (`fissa.left`) and writes in that party again only when the log is
  back (`Fissa::waits`). Do not write an entry around `Fissa::act`.
- **`sqlx` follows `p2panda-store`.** `fissa-node` names it for two statements
  that take deleted bytes out of the store's files. Same version, same features:
  raise it when p2panda raises its own, never alone.
- **The radio decides nothing.** `Radio.swift` and `Radio.kt` do what the node's
  commands say and report what came of it (ADR-0010). They are written twice and no
  test runs them, so a rule about who connects to whom goes in
  `crates/fissa-node/src/app/radio.rs`. A change to one of the two files is a change
  to both. What they announce and the two UUIDs must stay equal on both sides.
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

What the phone asks its owner comes from `app.json`: the texts for the local network,
the camera and Bluetooth, and Android's three Bluetooth permissions. The module's own
`android/src/main/AndroidManifest.xml` adds what `app.json` cannot say: that a search
is never used to tell where the phone is, and the older permissions for Android 10
and 11 only. `ios/` and `android/` are made by `expo prebuild`, so a change there is
lost: change `app.json` and run it again. A new Swift file in the module needs
`pod install` in `ios/` before Xcode sees it.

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
  tries again. Spotify replaces the refresh token on a refresh, so only the node
  refreshes, one at a time (`fissa-node/src/app/sign_in.rs`), and the app stores
  what the node then has (`apps/native/src/lib/spotify.ts`).
- **Spotify's Developer Policy decides parts of the UI.** Cover art is shown whole,
  with corners of 4 (8 on a large screen), nothing on top of it and no blur: the
  `Cover` component takes no radius for that reason. Where covers and titles show,
  Spotify's full logo and a link back show too (`SpotifyLink`): with a song that
  plays or is looked at, and once above each list of songs or playlists. A row of
  the queue opens `TrackSheet` and a row of the Add tab opens `SongSheet`: each
  shows the whole title and links to that song. A song of the recap opens in
  Spotify. The link says "OPEN SPOTIFY" on a phone with the Spotify app and "GET
  SPOTIFY FREE" on one without, where it leads to the store. The app may ask the
  phone that only because `app.json` names Spotify: `LSApplicationQueriesSchemes`
  for iOS, and `plugins/withSpotifyQuery.js` for Android's `<queries>`. A song's
  title is drawn by `SongName`, which puts the explicit mark after it: an "E", and
  Spotify's "19" badge on a phone whose region or clock is South Korea's. Nothing
  in the app uses Spotify's green, its fonts or a name that starts with "Spot". The
  policy also forbids games, selling anything in an app that plays music, and apps
  for venues. Read [the policy](https://developer.spotify.com/policy) and
  [the design guidelines](https://developer.spotify.com/documentation/design)
  before adding a feature that shows or plays Spotify content.
- **Spotify's Developer Terms ask for two pages and a way out.** The terms of use
  (`apps/site/src/pages/terms.astro`) hold the five points of the terms' section
  on users and data. The privacy policy (`privacy.astro`) holds what that section
  lists for one, cookies included. The app links both where a member can first
  connect Spotify, on the welcome and the name screen, and in Settings (`Legal`,
  `lib/site.ts`). The way out is the sign-out, in Settings and on the name screen:
  it deletes the tokens and takes off what came from the Spotify profile, the
  picture and the name. The app notes in secure storage (`fissa.spotify-name`)
  which name it took from Spotify; a name typed on the name screen stays. A
  member without a name is "Someone", and the app asks for a name where it
  already did: after the welcome and before joining. Both pages say what the
  app stores. Change the app and the pages together, and
  give a changed page a new date.
- **Still open against Spotify's rules.** The duel (`DuelStage`) stretches two
  covers and draws a gradient, words and the clock on them, which Spotify's
  artwork rule does not allow. It is the design in `fissa.pen`, kept as it is.
  The duel, its
  result and the points screen show a song without the logo or a link. A
  sign-out takes nothing out of the logs of a party the member was in, their
  name and picture included: those stay on every phone of that party until it
  is deleted there, which is at a leave or 30 days after the last thing happened
  in it (ADR-0012), and the terms give five days. A name taken from Spotify
  before the app noted where names come from stays. The address book keeps the
  ids and network addresses of the devices a phone met until the app is removed.
  The website has to be live before a review: the app's two links lead there.
- **Bluetooth runs on real phones only.** A simulator has none. There the radio
  says that it is off and the node asks nothing more, so everything else can be
  tried as before. Nothing of `Radio.swift` and `Radio.kt` is covered by a test
  (QA.md has the list to go through with two phones).
- **An iPhone announces little, and nothing in the background.** An app can
  announce a name and service UUIDs, in 28 bytes. With the app off the screen the
  UUIDs move to a place only another iPhone finds, and only when it looks for that
  exact UUID. The tag is in the UUID, so nobody can. A link that is open stays. A new
  one in the background needs iOS 26 and a running Live Activity (ADR-0015).
- **Android limits a search.** More than five starts in 30 seconds and the next ones
  find nothing, without an error. A search that runs for 30 minutes is turned into
  one that only listens along with other apps. `Radio.kt` starts its search once for
  a party and again every 15 minutes. Do not add a start per screen or per retry.
- **A release build of Android renames classes.** `android.enableMinifyInReleaseBuilds`
  is on. The Rust library finds `com.fissa.node.FissaNodeModule` and its six native
  methods by name, so `modules/fissa-node/android/consumer-rules.pro` keeps them. A
  seventh native method needs a line there.
- **No Spotify content goes into an AI coding tool.** Spotify's Developer Terms
  (for existing apps from 7 January 2027) allow its documentation and API shapes
  there, and nothing else: no titles, covers, playlists or account data. Test with
  made-up songs (the gallery, the stand-in in the tests), not with screenshots of
  a signed-in account.
- **A track in Spotify's own queue cannot be taken out.** The player puts one track
  there at a time and writes it down first
  ([ADR-0007](../adr/0007-the-next-track-is-lined-up-in-the-players-log.md)). Do not
  start a track that may be in that queue: it plays twice.
