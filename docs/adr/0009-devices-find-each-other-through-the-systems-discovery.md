---
status: accepted
---

# Devices find each other through the system's own service discovery

p2panda finds devices on a network by mDNS, and the node relied on that alone
(ADR-0002). It does not work on a real iPhone. p2panda sends its mDNS from a socket
of its own, and since iOS 14 an app may not send or hear multicast that way without
the entitlement `com.apple.developer.networking.multicast`, which Apple grants on
request. Without it iOS drops the packets and reports no error. A simulator shares
the Mac's network and is not held to this, so nothing we ran showed it.

Every app now also announces a Bonjour service, `_fissa._udp`, through the system:
`DNSServiceRegister` and `NWBrowser` on iOS, `NsdManager` on Android. The service
carries the port the node listens on and, in its TXT record, the node's id. An app
that sees another device's service resolves it to an IPv4 address and gives the node
that address with the `know` operation. From there p2panda connects, gossips and
syncs as before.

The code is in the app's native module (`RoomFinder.swift`, `RoomFinder.kt`). The
node does not know it exists.

## Why

- **The system may multicast where an app may not.** On iOS `mDNSResponder` does it
  on the app's behalf, with only the Local Network permission and the service named
  in `NSBonjourServices`. On Android `NsdManager` does, with no multicast lock to
  hold.
- **No wait for Apple.** The entitlement is a form and an answer that takes days or
  weeks, and a build cannot be signed with it until it is granted. Discovery must
  not depend on that.
- **Our own service, not p2panda's.** p2panda's advert carries a signed payload of
  its own format in the TXT record and drops what does not parse. Announcing it from
  outside means copying that format and following every change to it. Our service
  says two things, an id and a port, and `know` already existed for invites that
  carry an address.
- **One way on every platform.** Android could have kept p2panda's mDNS with a
  multicast lock. Then an iPhone and an Android phone would announce differently and
  an iPhone would still not hear the Android one.
- **p2panda's mDNS stays on.** It costs nothing, and it is what a Mac in a terminal
  and the tests use.

## What it costs

- **A device on the network can announce any id at any address.** The node then
  tries that address for that id. A connection only succeeds with the holder of the
  key, so a false advert wastes a dial and cannot stand in for anyone. An id that is
  not 64 hex digits is not passed on.
- **IPv4 only.** A link-local IPv6 address needs its interface with it, which `know`
  does not take. A network with only IPv6 finds nobody this way.
- **Little while an iPhone's app is in the background.** iOS suspends the app's sockets,
  so the advert is withdrawn when the time iOS gives it is up (at most 25 seconds) and
  placed again when it is back. On Android a party keeps it going
  ([ADR-0015](0015-the-party-goes-on-in-the-background.md)).
- **Native code in two languages that no test runs.** The Swift finder was run on a
  Mac against adverts made with `dns-sd`. On a phone it is checked by hand
  (`docs/steering/QA.md`).
- **A node in a terminal does not announce the service**, so a real iPhone does not
  find the `party` example by itself. `dns-sd -R <name> _fissa._udp local <port>
  id=<node id>` on the Mac announces it by hand.
- **A found device is also told to the address book as a listener in the lobby**,
  and the owner named in an invite as a device that has the party. p2panda's
  discovery would learn both by itself, but it visits the devices it knows one at a
  time and waits longer after each it cannot reach. A phone that left the room, or
  whose app is in the background, is such a device. Measured with six of them:
  17 seconds until a new device heard the party, and 15 to more than 30 until it
  had the queue after joining. With the hints: under half a second for both. The
  hint for the party names an overlay that `p2panda-net` derives with a private
  constant, copied into `node.rs`. A test with eight departed devices fails on its
  time limit if an upgrade changes it.
- **The owner named in an invite may have gone home.** Then joining by a code or a
  link falls back to discovery's pace. A party picked from the list does not: its
  beacon names the device that said it
  ([ADR-0011](0011-a-protocol-number-says-which-apps-can-be-at-one-party.md)).
