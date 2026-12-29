# Fissa

A shared Spotify queue for a party: everyone in the room adds tracks and votes, and the highest score plays next.

This branch (`rebuild`) is a ground-up rewrite with no server of ours. The phones in the room hold the party between them. Version 4, the one in the stores, lives on `main` and still uses the hosted server.

## Status

Early, but it runs. What exists:

- `crates/fissa-core`: the party model (queue, rounds, player lease, plays, people, the host and hand-over, rules, endings, points, spends and duels), the player's decisions (among them lining the next track up in Spotify's own queue before the current one ends) and the signed wire format, with tests. Builds for WebAssembly.
- `crates/fissa-node`: devices keep one party in sync with no relay and find each other on the local network, a Spotify Web API client, the loop that plays the queue, search through another member for someone without Spotify, storage that survives a restart, and the `App` the screens talk to.
- `crates/fissa-mobile`: the door from the app into the node, for iOS and Android.
- `apps/native/modules/fissa-node`: the Expo module that links the door, and the room finder: it announces the node through Bonjour on iOS and Android's service discovery, because p2panda's own mDNS is silent on a real iPhone (ADR-0009).
- `apps/native`: the Expo app, in the new design ([`docs/steering/DESIGN.md`](docs/steering/DESIGN.md)): first launch, home, joining by link or by scanning a QR code, choosing a speaker, the queue with voting, adding songs, your songs, who's here, room rules, wrapping up and the recap. `/gallery` shows every component.
- `apps/site`: the website as static pages for GitHub Pages: what Fissa is, the join page an invite leads to, and the privacy policy.

What has been seen working: the app on an iOS simulator joining a party hosted by a second node on the same Mac, and following its changes live; and on an Android emulator, against a party on the Mac: first launch, joining by link, voting, the people and rules screens as guest and as host, a hand-over, ending the party, the recap and leaving.

Not there yet: nothing has run on a real phone, nobody has signed in to Spotify from the app or played a track on a real account, two phones have not found each other on a real Wi-Fi network, the website is not live, and there is no Bluetooth link.

## Layout

```
crates/
  fissa-core/    the party model: operations in, one state out, no I/O
  fissa-node/    what runs on a device: sync, Spotify, the player, the App
  fissa-mobile/  the door for the app: a C ABI for iOS, JNI for Android
apps/
  native/        the Expo app (phone, tablet, Mac)
    modules/fissa-node/   the Expo module: links fissa-mobile, finds the room
  site/          the website (Astro, static, for GitHub Pages)
docs/
  adr/           decision records (0002 is the rebuild, 0003 the bridge)
  steering/      TECH.md is current; the others still describe version 4
scripts/
  gates.sh       every check a change has to pass
```

Built and not yet tried where it counts: the Bluetooth link has never met a radio, and nobody has signed in to Spotify from this app on a real phone. `docs/steering/QA.md` lists what to try with two phones. Still to come: a first store build and the cut-over from version 4.

## Releasing

Version 5 replaces version 4 in the stores under the same names: bundle identifier `org.reactjs.native.example.fissa`, Android package `com.fissa`, URL scheme `com.fissa` (which is also the Spotify redirect), and the same EAS project.

1. **Version numbers.** `eas.json` takes the build number from EAS (`appVersionSource: remote`). Version 4's last Android version code was 4006, and Play refuses a lower one. Set the number once, above that, before the first build: `eas build:version:set --platform android`. Do the same for iOS if App Store Connect holds a higher build number than EAS knows.
2. **Build.** In `apps/native`: `eas build --profile preview --platform all` for a build to put on your own phones, `--profile production` for the stores. The builder installs Rust itself (`scripts/eas-rust.sh`). Set `EXPO_PUBLIC_JOIN_PAGE` and, when the site is not at the default address, `EXPO_PUBLIC_SITE` in the profile or in EAS.
3. **Try it on two phones** before the stores see it: the checklists in `docs/steering/QA.md`.
4. **Spotify's dashboard.** See "The Spotify app" below. The redirect URI does not change.
5. **Store listings.** Both stores ask again what the app collects and why it uses Bluetooth, the local network and the camera. The privacy policy and the terms of use are the site's `/privacy` and `/terms`.
6. **The cut-over.** Tag what `main` is now (`git tag v4 origin/main && git push origin v4`), then make `main` this branch. That is not a fast-forward: `main` on GitHub was rewritten after this branch left it, so the two share no commit. Either push this branch over it (`git push origin rebuild:main --force-with-lease`, the tag keeps version 4) or merge with `--allow-unrelated-histories`. Pages deploys from `main`, so the site goes live with that push once Pages is on. Version 4's server can be switched off when the stores have rolled version 5 out; a phone that still runs version 4 stops working then.

To put the site live: turn Pages on in the repository's settings with GitHub Actions as the source (it deploys from `main`), then build the app with `EXPO_PUBLIC_JOIN_PAGE` set to the site's `/j` page, so invite links and QR codes lead there. The app's links to the terms of use and the privacy policy lead to the site already: to `EXPO_PUBLIC_SITE`, or to `https://xiduzo.github.io/t3-fissa` without it.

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

Then type `add <id> <name>`, `up <id>`, `down <id>`, `host <n>`, `end` or `quit` (an unknown command lists them all). Open the invite in the app with `com.fissa://join?invite=fissa1-…`, or paste the code on the home screen.

An Android emulator cannot find a node on the Mac by itself. Give the link the node's address: `com.fissa://join?invite=fissa1-…&at=10.0.2.2:<port>`, where the port is the node's UDP port (`lsof -nP -iUDP | grep party`).

## The Spotify app

What to fill in for the app in [Spotify's developer dashboard](https://developer.spotify.com/dashboard).
Spotify shows the name on its sign-in page.

| Field        | Value |
| ------------ | ----- |
| App name     | `Fissa` |
| Description  | Fissa lets friends in one room build a queue together. Everyone adds songs and votes, and the song with the most votes plays next on the host's Spotify Premium account. No Fissa account and no server: everything stays on the phones in the room. |
| Website      | The address of the site, once it is live |
| Redirect URI | `com.fissa://redirect` |
| APIs used    | Web API |

A review can ask for two more addresses: the terms of use are the site's `/terms`
and the privacy policy its `/privacy`. The app links both, so the site has to be
live first. The stores ask for the privacy policy's address too.

Spotify's [Developer Policy](https://developer.spotify.com/policy) sets the limits for
these words: the name must not begin with "Spot" or sound like Spotify, and nothing
may suggest that Spotify made or backs the app. Saying what the app does "on Spotify"
is fine. Keep games, venues and money out of the description: the policy forbids all
three.

## License

MIT, see [LICENSE](LICENSE).
