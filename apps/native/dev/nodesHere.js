// Lists the fissa nodes that run on this Mac: an app on an iOS simulator, the
// `party` example in a terminal. They announce themselves by mDNS, which does
// not reach into the Android emulator's private network. The dev server passes
// the list on, and `src/lib/emulator.ts` gives it to the emulator's node.

const { spawn, execFile } = require("node:child_process");

const app = require("../app.json");

const PATH = "/fissa-nodes";
/** The name p2panda announces under. iOS needs it in the app's own list too. */
const SERVICE = app.expo.ios.infoPlist.NSBonjourServices[0];
/** `dns-sd` never ends by itself. What it knows it says at once. */
const LISTEN_MS = 700;

/** A node's key as the app writes it: mDNS has it in base32, the app in hex. */
function toHex(base32) {
  const digits = "abcdefghijklmnopqrstuvwxyz234567";
  let bits = "";
  for (const letter of base32.toLowerCase()) {
    const value = digits.indexOf(letter);
    if (value < 0) return null;
    bits += value.toString(2).padStart(5, "0");
  }
  const bytes = bits.match(/.{8}/g) ?? [];
  if (bytes.length !== 32) return null;
  return bytes.map((byte) => Number.parseInt(byte, 2).toString(16).padStart(2, "0")).join("");
}

function announced() {
  return new Promise((resolve) => {
    let said = "";
    const browse = spawn("dns-sd", ["-Z", SERVICE, "local"], { stdio: ["ignore", "pipe", "ignore"] });
    const stop = setTimeout(() => browse.kill(), LISTEN_MS);
    const done = () => {
      clearTimeout(stop);
      resolve(said);
    };
    browse.stdout.on("data", (part) => (said += part));
    browse.on("error", done);
    browse.on("close", done);
  });
}

/** The UDP ports open on this Mac, to leave out phones elsewhere on the network. */
function openPorts() {
  return new Promise((resolve) => {
    // `lsof` also exits with 1 when it could not look at everything.
    execFile("lsof", ["-nP", "-iUDP", "-Fn"], (_error, said) => {
      resolve(new Set([...(said ?? "").matchAll(/:(\d+)$/gm)].map((found) => Number(found[1]))));
    });
  });
}

async function nodesHere() {
  if (process.platform !== "darwin") return [];
  const [records, ports] = await Promise.all([announced(), openPorts()]);
  const nodes = new Map();
  for (const [, name, port] of records.matchAll(/^([a-z2-7]+)\.\S+\s+SRV\s+\d+\s+\d+\s+(\d+)\s/gm)) {
    const id = toHex(name);
    if (id !== null && ports.has(Number(port))) nodes.set(id, { id, port: Number(port) });
  }
  return [...nodes.values()];
}

let looking;

/** Answers `/fissa-nodes`; every other request goes on to Metro. */
function withNodesHere(metro) {
  return (request, response, next) => {
    if (request.url?.split("?")[0] !== PATH) return metro(request, response, next);
    looking ??= nodesHere().finally(() => (looking = undefined));
    looking.then(
      (nodes) => {
        response.setHeader("Content-Type", "application/json");
        response.end(JSON.stringify(nodes));
      },
      (error) => next(error),
    );
  };
}

module.exports = { nodesHere, withNodesHere };
