# Fissa

A shared Spotify queue for a party: everyone in the room adds tracks and votes, and the highest score plays next.

This branch (`rebuild`) is a ground-up rewrite with no server of ours. The phones in the room hold the party between them. Version 4, the one in the stores, lives on `main` and still uses the hosted server.

## Status

Early. What exists:

- `crates/fissa-core`: the party model (queue, rounds, player lease, plays, roles, points) and the signed wire format, with tests. Builds for WebAssembly.
- `apps/native`: an empty Expo app carrying Fissa's name, icon and store identifiers.

Nothing connects yet: no sync between devices, no Spotify, no screens.

## Layout

```
crates/
  fissa-core/    the party model: operations in, one state out, no I/O
apps/
  native/        the Expo app (phone, tablet, Mac)
docs/            decision records (ADR-0002 is the rebuild) and steering notes (still version 4)
scripts/
  gates.sh       every check a change has to pass
```

Still to come: `crates/fissa-node` (sync over Wi-Fi and Bluetooth, Spotify), `crates/fissa-mobile` (the bridge to the app) and `apps/site` (the website, on GitHub Pages).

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
```

## License

MIT, see [LICENSE](LICENSE).
