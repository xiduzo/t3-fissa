import assert from "node:assert/strict";
import { test } from "node:test";

import { appLink, read, themeOf } from "./invite.ts";

const topic = "3fa9c1d2e4b5a6978877665544332211ffeeddccbbaa99887766554433221100";
const owner = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
const invite = `fissa1-${topic}-${owner}`;

test("an invite in the fragment is read, with or without the #", () => {
  assert.deepEqual(read(`#${invite}`), { is: "invite", join: { invite } });
  assert.deepEqual(read(invite), { is: "invite", join: { invite } });
});

test("an invite of an app with another protocol number is read too", () => {
  const newer = `fissa2-${topic}-${owner}`;
  assert.deepEqual(read(`#${newer}`), { is: "invite", join: { invite: newer } });
});

test("no fragment is no invite", () => {
  assert.deepEqual(read(""), { is: "none" });
  assert.deepEqual(read("#"), { is: "none" });
});

test("anything else is a bad invite", () => {
  for (const bad of [
    "#hello",
    "#fissa1",
    `#fissa-${topic}-${owner}`,
    `#fissax-${topic}-${owner}`,
    `#fissa1-${topic}`,
    `#fissa1-${topic.slice(2)}-${owner}`,
    `#fissa1-${topic}-${owner}ff`,
    `#fissa1-${topic}-${owner}-extra`,
    `#fissa1-${"g".repeat(64)}-${owner}`,
    `#${invite}?x=1`,
    `#${invite}/../x`,
    `#javascript:alert(1)`,
    `#${invite}%`,
    `#at=10.0.2.2:4000`,
  ]) {
    assert.deepEqual(read(bad), { is: "bad" }, bad);
  }
});

test("capitals and percent-encoding are read as the same invite", () => {
  assert.deepEqual(read(`#${invite.toUpperCase().replace("FISSA", "fissa")}`).is, "invite");
  assert.deepEqual(read(`#${encodeURIComponent(invite)}`), { is: "invite", join: { invite } });
});

test("the host's address comes along when it is one", () => {
  assert.deepEqual(read(`#${invite}&at=10.0.2.2:4000`), {
    is: "invite",
    join: { invite, at: "10.0.2.2:4000" },
  });
  assert.deepEqual(read(`#${invite}&at=192.168.1.20%3A4000,[fe80::1]:4001`), {
    is: "invite",
    join: { invite, at: "192.168.1.20:4000,[fe80::1]:4001" },
  });
});

test("an address that is not one is left out, and the invite still stands", () => {
  for (const at of ["", "example.com:80", "10.0.2.2", "10.0.2.256:1", "10.0.2.2:70000", "10.0.2.2:0", "[zz]:1", "%"]) {
    assert.deepEqual(read(`#${invite}&at=${at}`), { is: "invite", join: { invite } }, at);
  }
  assert.deepEqual(read(`#${invite}&at=nope,10.0.2.2:4000`), {
    is: "invite",
    join: { invite, at: "10.0.2.2:4000" },
  });
});

test("the app link is the one the app's join screen reads", () => {
  assert.equal(appLink({ invite }), `com.fissa://join?invite=${invite}`);
  assert.equal(
    appLink({ invite, at: "10.0.2.2:4000,[fe80::1]:4001" }),
    `com.fissa://join?invite=${invite}&at=10.0.2.2%3A4000%2C%5Bfe80%3A%3A1%5D%3A4001`,
  );
  const link = new URL(appLink({ invite, at: "10.0.2.2:4000" }));
  assert.equal(link.searchParams.get("invite"), invite);
  assert.equal(link.searchParams.get("at"), "10.0.2.2:4000");
});

test("the theme follows the first byte of the topic, as in the app", () => {
  // 0x3f is 63, and 63 % 6 is 3.
  assert.equal(themeOf(invite), "blueey");
  assert.equal(themeOf(`fissa1-00${topic.slice(2)}-${owner}`), "pinkey");
  assert.equal(themeOf("nonsense"), "pinkey");
});
