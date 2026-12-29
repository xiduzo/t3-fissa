---
status: accepted
---

# A link's bytes cross the door as bytes, and the node still calls nothing

ADR-0003 lets only strings cross between the app and the node. A link breaks that
rule in one place. A link is two phones of one party joined by a stream of bytes that
something other than the network carries: Bluetooth, when they are in one room and
not on one Wi-Fi (`crates/fissa-node/src/link.rs`). The phone's native code holds the
connection. The node reads and writes what goes over it. So those bytes have to cross
the door, many times a second, in both directions.

`crates/fissa-mobile/src/radio.rs` adds three C functions for it, and `android.rs` a
JNI twin of each:

```c
int32_t  fissa_link_received(uint64_t link, const uint8_t *bytes, size_t len);
intptr_t fissa_link_next(uint64_t link, uint8_t *into, size_t cap, uint32_t timeout_ms);
intptr_t fissa_radio_next(uint8_t *into, size_t cap, uint32_t timeout_ms);
```

The first hands the node what arrived on a connection. The second fetches what the
node has for a connection. The third fetches the next thing the node asks of the
radio, as JSON. Everything else about the radio is a string through `fissa_call`: the
native side reports what happened with the operation `radio`.

## Decisions

- **Bytes cross as bytes, in a buffer the caller owns.** The native side brings the
  buffer both ways and keeps it. The node copies in or out during the call. Nothing
  is handed over to be given back, so there is no function to free it and no lifetime
  to agree on.
- **Only a link's bytes.** No other data becomes binary. What the radio reports is
  JSON, and what it is asked to do is JSON. `view`, `version` and every other
  operation are as ADR-0003 left them.
- **The node still calls nothing.** There is no callback. The native side asks, from
  threads of its own: one waits in `fissa_radio_next`, and one for each connection
  waits in `fissa_link_next`. Each call waits up to the time it names and then
  answers 0.
- **A link is a number, not a handle.** The native side picks the number when it
  reports a connection open (`{"event":"opened","link":41,…}`). The node keeps
  nothing that the native side must release. A number the node does not know answers
  -1, which means: close the connection. That is also how the node ends a link.
- **The call is the brake.** `fissa_link_received` returns when the node took the
  bytes. While the node is behind it does not return, the native side does not read,
  and the other phone stops sending. Nobody counts bytes across the door.
- **The native side decides nothing.** What to announce, which phone to connect to,
  which link to keep and when to close one are the node's (`app/radio.rs`,
  `link/links.rs`). The native side does what a command says and reports what came of
  it. So the policy is tested in Rust, with a test in place of two radios.
- **`ABI_VERSION` stays 2.** The three functions and the `radio` operation are new.
  Nothing that existed changed.

## Why

- **A string is the wrong shape for these bytes.** Through `fissa_call` each piece
  would be base64 in JSON: a third larger, written and read on both sides, with a
  string to allocate and free for every piece. A radio hands over a few hundred bytes
  at a time, so a party of a few hundred entries is hundreds of such calls.
- **Asking needs a way to wait.** `fissa_call` answers at once. To fetch bytes with
  it the native side would ask again and again, and pay for every empty answer. A
  call that waits costs nothing while nothing happens.
- **Waiting is not a callback.** ADR-0003 refused callbacks because they arrive on a
  thread that neither Expo nor React expects. Here the thread is the caller's own: it
  asked, and the answer comes back on it.
- **JavaScript does not see any of this.** Swift and Kotlin call the three functions.
  They are not in the module that the app's TypeScript imports. For the app, the door
  is still strings.
- **Numbers from the native side cannot dangle.** If the node made the numbers, the
  native side would wait for an answer before it knew what its own connection is
  called, and a late event could name a link that is gone. The native side already
  has to tell its connections apart.

## What it costs

- **More unsafe code at the door.** Three functions take a pointer and a length from
  C and trust both. `fissa-mobile` is the only crate that may contain unsafe code,
  and each block says why it is sound. The node fetches into memory of its own first
  and copies once more, so that Rust never looks at memory the caller did not write.
- **A thread for each connection.** A phone keeps at most four links, so at most five
  threads wait in these functions. A thread in `fissa_link_received` is held for as
  long as the node is behind, or until the link ends.
- **A second contract that no type checks.** A wrong link number, a wrong length or a
  buffer that is freed too early is not caught by a compiler on either side. The
  tests of `fissa-mobile` go through the C functions with a second node as the other
  phone. No test runs the JNI twins: they compile only for Android.
- **Five native method names on Android, not two.** Renaming the Kotlin class or one
  of its native methods breaks the link at the first call, as in ADR-0003. The keep
  rule for a release build has to name all five.
- **A command has to fit the buffer.** `fissa_radio_next` answers -2 when it does
  not, and keeps the command for the next call. No command is longer than 1024
  bytes, and the node drops a device name over 128 bytes for that reason.
- **It is written before the radio.** No Swift or Kotlin calls these functions yet.
  The shape may have to change when CoreBluetooth and Android's Bluetooth stack are
  on the other side. A change to one of the three then raises `ABI_VERSION`.
