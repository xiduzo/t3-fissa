// Words the screens before a party share.

import type { View } from "fissa-node";

/** A name cut to fit in a button, which shows one line. */
export function short(text: string, max: number): string {
  const clean = text.trim();
  return clean.length <= max ? clean : `${clean.slice(0, max - 1).trimEnd()}…`;
}

export function firstName(name: string): string {
  return name.trim().split(/\s+/)[0] ?? "";
}

/** The invite in what a member pasted: a link with `invite=`, or the code itself. */
export function inviteFrom(text: string): string {
  const found = /[?&]invite=([^&#\s]+)/.exec(text)?.[1];
  if (found === undefined) {
    return text.trim();
  }
  try {
    return decodeURIComponent(found);
  } catch {
    return found;
  }
}

/** What a new fissa is called until its host renames it in the room rules. */
export function roomName(view: Pick<View, "profile">): string | undefined {
  const name = firstName(view.profile?.name ?? "");
  return name === "" ? undefined : `${name}'s fissa`;
}

/** What to call a fissa that is nearby. */
export function nearbyName(fissa: { name: string; hostName: string }): string {
  if (fissa.name !== "") {
    return fissa.name;
  }
  return fissa.hostName === "" ? "A fissa" : `${fissa.hostName}'s fissa`;
}

export function peopleHere(count: number): string {
  if (count <= 0) {
    return "Just started";
  }
  return count === 1 ? "1 person here" : `${count} people here`;
}

/** The link that opens the app on the join screen. */
export function inviteLink(invite: string): string {
  return `com.fissa://join?invite=${encodeURIComponent(invite)}`;
}
