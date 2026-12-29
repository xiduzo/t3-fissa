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

/**
 * An invite code wherever it sits in a text: in a link, on the join page, alone.
 * The number after `fissa` is the protocol number of the app that wrote it.
 * What follows is for that app to shape, so an invite of a newer app is found
 * too and the node can say that this one has to update. It is at least 16
 * letters, digits, dashes or underscores: a fissa called "fissa2-night" in a
 * shared text is not taken for one.
 */
export function inviteIn(text: string): string | null {
  return /fissa\d+-[\w-]{16,}/i.exec(text)?.[0] ?? null;
}

/** The invite in what a member pasted: a link, or the code itself. */
export function inviteFrom(text: string): string {
  return inviteIn(text) ?? text.trim();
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

/** What to say about a fissa on another version of the app: who has to update. */
export const otherVersion = {
  newer: {
    title: "Update Fissa to join",
    body: "This fissa runs a newer Fissa than your phone.",
  },
  older: {
    title: "This fissa runs an older Fissa",
    body: "Ask the people there to update. Then you can join.",
  },
} as const;

export function peopleHere(count: number): string {
  if (count <= 0) {
    return "Just started";
  }
  return count === 1 ? "1 person here" : `${count} people here`;
}

/**
 * The web page that opens the app on an invite and shows the store buttons to
 * someone without it (`apps/site`, the `/j` page). Set when the site is live.
 */
export const joinPage = process.env.EXPO_PUBLIC_JOIN_PAGE;

/**
 * The link to share and to put in the QR code: the join page when there is one,
 * and until then the link that opens the app itself.
 */
export function inviteLink(invite: string): string {
  if (joinPage !== undefined && joinPage !== "") {
    return `${joinPage}#${invite}`;
  }
  return `com.fissa://join?invite=${encodeURIComponent(invite)}`;
}
