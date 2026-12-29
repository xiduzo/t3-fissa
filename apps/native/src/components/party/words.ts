// What the party screens say, so each of them says it the same way.

import { FissaError, type Track } from "fissa-node";

import { reason } from "@/lib/party";

/** The stable code of a call the node refused, or null for another failure. */
export function codeOf(error: unknown): string | null {
  return error instanceof FissaError ? error.code : null;
}

/** Whether a call failed because Spotify no longer knows this device. */
export function needsSpotify(error: unknown): boolean {
  const code = codeOf(error);
  return code === "spotify-signed-out" || code === "not-signed-in";
}

/** Why a call was refused, in words for the member. */
export function refusal(error: unknown): string {
  switch (codeOf(error)) {
    case "out-of-spots":
      return "You've used your songs for this hour.";
    case "explicit":
      return "This room keeps explicit songs out.";
    case "closing":
      return "The fissa is wrapping up. No new songs tonight.";
    case "already-queued":
      return "That song is already in the queue. Vote it up instead.";
    case "not-queued":
      return "That song already left the queue.";
    case "not-the-host":
      return "Only the host can do that.";
    case "nothing-playing":
      return "Nothing is playing right now.";
    case "not-signed-in":
    case "spotify-signed-out":
      return "Spotify signed you out. Sign in again to go on.";
    case "spotify-failed":
      return "Spotify didn't answer. Try again in a moment.";
    case "search-unanswered":
      return "Nobody with Spotify answered. Try again in a moment.";
    case "search-too-fast":
      return "That was a lot of searching. Wait a moment and try again.";
    case "lined-up":
      return "That song plays next and stays as it is.";
    case "not-in-a-party":
    case "not-a-member":
      return "You're not in this fissa any more.";
    default:
      return reason(error);
  }
}

/**
 * Why a search gave nothing, for the screen that shows it. A `guest` has no
 * Spotify of their own: someone else in the fissa looks songs up for them.
 */
export function searchFailure(error: unknown, guest: boolean): { title: string; body: string } {
  const code = codeOf(error);
  if (guest && code === "not-signed-in") {
    return {
      title: "Nobody here to ask",
      body: "Nobody else in the fissa can look songs up right now. Sign in to Spotify to search yourself.",
    };
  }
  if (code === "search-unanswered") {
    return {
      title: "Nobody answered",
      body: "Someone in the fissa with Spotify looks songs up for you, and nobody did this time.",
    };
  }
  if (code === "search-too-fast") {
    return { title: "That was a lot of searching", body: "Wait a moment and try again." };
  }
  return { title: "Spotify didn't come through", body: refusal(error) };
}

/** A score with its sign: "+5", "0", "−2". */
export function signed(score: number): string {
  // A real minus sign: as wide as the plus.
  return score > 0 ? `+${score}` : score < 0 ? `−${-score}` : "0";
}

/** A score in words: "+3 votes", "+1 vote", "0 votes". */
export function votes(score: number): string {
  return `${signed(score)} ${Math.abs(score) === 1 ? "vote" : "votes"}`;
}

/** A count of songs: "1 song", "4 songs". */
export function songs(count: number): string {
  return count === 1 ? "1 song" : `${count} songs`;
}

/** Names in a sentence: "Noor", "Noor and Ayo", "Noor, Ayo and Lise", "Noor, Ayo and 3 others". */
export function listNames(names: readonly string[]): string {
  const [first = "", second = "", third = ""] = names;
  if (names.length <= 1) {
    return first;
  }
  if (names.length === 2) {
    return `${first} and ${second}`;
  }
  if (names.length === 3) {
    return `${first}, ${second} and ${third}`;
  }
  return `${first}, ${second} and ${names.length - 2} others`;
}

/** A track's artists in a line. */
export function artistsOf(track: Track): string {
  return track.artists.join(", ");
}
