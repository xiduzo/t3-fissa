// The questions the host answers before something happens to someone, as the
// platform's own alerts.

import * as fissa from "fissa-node";

import { askThen } from "@/lib/ask";
import { personName } from "@/lib/format";

import { whatLeaves } from "./words";

/** Asks, then makes this person the host. Resolves to whether it happened. */
export function askHandOver(person: fissa.Person): Promise<boolean> {
  const name = personName(person.name);
  return askThen(
    {
      title: `Make ${name} the host?`,
      body: `${name} can skip and remove songs, change the rules and wrap up the night. You can't any more, unless ${name} hands it back. All votes and songs stay.`,
      yes: `Make ${name} host`,
      no: "Stay the host",
    },
    () => fissa.handOver(person.id),
  );
}

/** Asks, then removes this person from the party. Resolves to whether it happened. */
export function askRemove(person: fissa.Person): Promise<boolean> {
  const name = personName(person.name);
  return askThen(
    { title: `Remove ${name}?`, body: whatLeaves(person.tracks), yes: `Remove ${name}`, destructive: true },
    () => fissa.remove(person.id),
  );
}
