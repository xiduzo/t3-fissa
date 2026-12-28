# Fissa

A shared Spotify queue for a party: everyone in the room adds tracks and votes, and the highest score plays next.

This branch (`rebuild`) is a ground-up rewrite with no server of ours. The phones in the room hold the party between them. Version 4, the one in the stores, lives on `main` and still uses the hosted server.

## Status

Early, but it runs. What exists:

- `crates/fissa-core`: the party model (queue, rounds, player lease, plays, roles, points), the player's decisions and the signed wire format, with tests. Builds for WebAssembly.
- `crates/fissa-node`: devices keep one party in sync with no relay and find each other on the local network, a Spotify Web API client, the loop that plays the queue, storage that survives a restart, and the `App` the screens talk to.
- `crates/fissa-mobile`: the door from the app into the node, for iOS and Android.
- `apps/native`: the Expo app. It hosts or joins a party by invite, shows what plays and the queue, votes, searches Spotify and adds tracks.

What has been seen working: the app on an iOS simulator joining a party hosted by a second node on the same Mac, and following its changes live; and the app starting on an Android emulator and joining by invite link.

Not there yet: nothing has run on a real phone, nobody has signed in to Spotify from the app or played a track on a real account, two phones have not found each other on a real Wi-Fi network, and there is no Bluetooth link.

## Layout

```
crates/
  fissa-core/    the party model: operations in, one state out, no I/O
  fissa-node/    what runs on a device: sync, Spotify, the player, the App
  fissa-mobile/  the door for the app: a C ABI for iOS, JNI for Android
apps/
  native/        the Expo app (phone, tablet, Mac)
    modules/fissa-node/   the Expo module that links fissa-mobile
docs/
  adr/           decision records (0002 is the rebuild, 0003 the bridge)
  steering/      TECH.md is current; the others still describe version 4
scripts/
  gates.sh       every check a change has to pass
```

Still to come: the Bluetooth link, roles and hand-over, store builds, and `apps/site` (the website, on GitHub Pages).

## Working on it

You need [Bun](https://bun.sh), Rust (the version in `rust-toolchain.toml` installs itself) and Node, which the Expo CLI still runs on.

```sh
bun install          # JavaScript dependencies
bun run native       # start the app's dev server
bun run gates        # all checks: Rust format, lint, tests, WebAssembly build, types, expo-doctor
```

The Rust crates are standalone, each with its own lockfile. There is no cargo workspace, so run cargo from inside a crate:

```sh
cd crates/fissa-core && cargo test
cd crates/fissa-node && cargo test
```

### On a simulator or a phone

The native build compiles the Rust library itself, so it needs the phone targets:

```sh
rustup target add aarch64-apple-ios aarch64-apple-ios-sim   # iOS
rustup target add aarch64-linux-android                      # Android, plus an NDK
cd apps/native
bunx expo prebuild     # generates ios/ and android/, which are not checked in
bun run ios            # or: bun run android
```

### A second device with no phone

A party from the command line, on the same network as the app:

```sh
cd crates/fissa-node
cargo run --example party -- host          # prints an invite
cargo run --example party -- join fissa1-…
```

Then type `add <id> <name>`, `up <id>`, `down <id>`, `skip` or `quit`. Open the invite in the app with `com.fissa://join?invite=fissa1-…`, or paste the code on its first screen.

## License

MIT, see [LICENSE](LICENSE).
