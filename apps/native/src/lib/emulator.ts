// The Android emulator is on a private network, so its node hears no mDNS from
// the Mac or the iOS simulator. While developing, the dev server says which
// nodes run on the Mac (`dev/nodesHere.js`) and this tells the node where they
// are. From there p2panda does what it does on a real network.

import * as fissa from "fissa-node";
import { Platform } from "react-native";

const POLL_MS = 5_000;
/** The Mac, as the emulator sees it. */
const MAC = "10.0.2.2";

let polling = false;

/** Keeps the node told of the nodes on the Mac. Does nothing on a real phone. */
export function meetTheMac(): void {
  if (!__DEV__ || polling || Platform.OS !== "android" || !Platform.constants.Model.startsWith("sdk_")) return;
  polling = true;
  const known = new Map<string, number>();
  const look = async () => {
    try {
      const answer = await fetch("/fissa-nodes");
      const nodes = (await answer.json()) as { id: string; port: number }[];
      for (const { id, port } of nodes) {
        // A node that restarts keeps its key and gets another port.
        if (known.get(id) === port) continue;
        await fissa.know(id, [`${MAC}:${port}`]);
        known.set(id, port);
      }
    } catch {
      // The dev server is away for a moment.
    }
    setTimeout(() => void look(), POLL_MS);
  };
  void look();
}
