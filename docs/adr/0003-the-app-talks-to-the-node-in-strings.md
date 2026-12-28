---
status: accepted
---

# The app talks to the node in strings, and polls

The Expo app reaches the Rust node through `crates/fissa-mobile`. Its whole surface is
one call: the name of an operation and a JSON request in, a JSON answer out
(`{"value": …}` or `{"error": …, "code": …}`). iOS links it as a static library with
three C functions; Android loads it as a shared library with two JNI functions. Both
end in the same `fissa_mobile::call`. The pattern is the one `yapyap` runs in
production.

## Decisions

- **Only strings cross the boundary.** No handles, no callbacks. A handle needs a
  lifetime both sides agree on, and a callback arrives on a thread neither Expo nor
  React expects. A string has neither problem, and a party's whole view is a few
  kilobytes.
- **The app polls.** There is no push from native to JavaScript. The app reads
  `version`, a counter that only goes up, a few times a second and fetches `view` when
  it has moved. `view` is everything a screen shows, so there is one read to keep right.
- **`fissa-node::app::App` holds the behaviour.** The bridge only turns JSON into a
  call and back, so everything the app can do is tested in Rust without a phone.
- **An ABI version, checked once.** The app refuses a library with another
  `ABI_VERSION`. New operations and new optional fields do not raise it; a renamed,
  removed or changed one does.
- **Nothing binary is checked in.** The podspec and the Gradle file run cargo inside
  the native build, for the SDK or ABI being built. A phone build therefore needs
  rustup and the targets in the README.
- **The Spotify client brings its own TLS.** It uses rustls with ring and Mozilla's
  root certificates, compiled in. reqwest's default (aws-lc and the platform
  verifier) needs a C build per target and, on Android, a Kotlin component that must
  be initialised first. The cost: rustls marks ring as deprecated because it has no
  post-quantum key exchange, and the app does not follow certificate authorities the
  user added to the phone.
- **The device's secret passes through JavaScript.** `start` returns it and the app
  keeps it in the keychain (`expo-secure-store`). Keeping it in Rust would need a
  keychain binding per platform.

## Consequences

- Renaming the Kotlin package, the class or its two native methods breaks the link
  to `crates/fissa-mobile/src/android.rs`, and only at the first call. A release
  build needs a keep rule for those names.
- iOS only lets an app browse for Bonjour services named in its Info.plist. p2panda
  derives the service name from the network id, so `app.json` carries that name and
  a test in `fissa-mobile` fails when the two drift apart.
- A change that is slow to compute blocks the caller: the bridge runs each call to
  its end. Calls that touch the network go through the async `call`; only `version`
  and `view` use the synchronous one.
