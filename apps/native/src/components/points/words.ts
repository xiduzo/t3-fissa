// What the points and duel screens say, so each of them says it the same way.

import type { Buy, Duel, Offer, Shop, Spend, Tag, Waiting } from "fissa-node";

import type { IconName } from "@/components/Icon";
import { codeOf, refusal } from "@/components/party/words";
import { personName, timeOfDay } from "@/lib/format";

interface Words {
  /** "Boost" */
  title: string;
  icon: IconName;
  /** What it does, as on the list of things to buy. */
  line: string;
  /** After a name: "Noor boosted Borrowed Bicycle". */
  did: string;
  /** After "spent 40 points to": "cut the line with". */
  to: string;
}

const words: Record<Buy, Words> = {
  boost: { title: "Boost", icon: "trending-up", line: "+3 votes on your song", did: "boosted", to: "boost" },
  cutTheLine: {
    title: "Cut the line",
    icon: "fast-forward",
    line: "Plays right after this song · once an hour",
    did: "cut the line with",
    to: "cut the line with",
  },
  duel: {
    title: "Call a duel",
    icon: "zap",
    line: "Your song against the one after it",
    did: "called a duel for",
    to: "call a duel for",
  },
  extraSpot: {
    title: "Extra spot",
    icon: "plus-circle",
    line: "Add one more song this hour",
    did: "got an extra spot",
    to: "get an extra spot",
  },
  shield: {
    title: "Skip shield",
    icon: "lock",
    line: "Can't be skipped for 30 min · top 3 DJs only",
    did: "shielded",
    to: "shield",
  },
};

export function buyWords(what: Buy): Words {
  return words[what];
}

/** A number of points: "1 point", "40 points". */
export function points(count: number): string {
  return count === 1 ? "1 point" : `${count} points`;
}

/** One line of the feed: "Noor boosted Borrowed Bicycle". */
export function spendLine(spend: Pick<Spend, "byName" | "byMe" | "what" | "track">): string {
  const who = spend.byMe ? "You" : personName(spend.byName);
  const did = words[spend.what].did;
  return spend.track === null ? `${who} ${did}` : `${who} ${did} ${spend.track.name}`;
}

/** The news of one spend: "Noor spent 40 points to cut the line with Borrowed Bicycle". */
export function spendNews(spend: Spend): string {
  const who = spend.byMe ? "You" : personName(spend.byName);
  const to = words[spend.what].to;
  return `${who} spent ${points(spend.price)} to ${spend.track === null ? to : `${to} ${spend.track.name}`}`;
}

/** What the button that buys says: "Boost Borrowed Bicycle · 10 points". */
export function buyTitle(what: Buy, price: number, track: string | null): string {
  // A long name would push the price off the button.
  const song = track !== null && track.length <= 18 ? track : "this song";
  switch (what) {
    case "boost":
      return `Boost ${song} · ${points(price)}`;
    case "cutTheLine":
      return `Cut the line · ${points(price)}`;
    case "duel":
      return `Call a duel · ${points(price)}`;
    case "extraSpot":
      return `Get an extra spot · ${points(price)}`;
    case "shield":
      return `Shield ${song} · ${points(price)}`;
  }
}

/** Why something cannot be bought, from a code of `spend` or of an offer. */
function whyNot(code: string | null, at: { price?: number; have?: number; againAtMs?: number | null }): string | null {
  switch (code) {
    case "no-track":
      return "None of your songs wait in the queue.";
    case "not-enough-points":
      return at.price === undefined || at.have === undefined
        ? "You don't have the points for that."
        : `That costs ${points(at.price)}. You have ${at.have}.`;
    case "cut-used":
      return at.againAtMs == null
        ? "You can cut the line once an hour."
        : `You can cut the line again at ${timeOfDay(at.againAtMs)}.`;
    case "not-top-three":
      return "Only tonight's top 3 DJs can shield a song.";
    case "no-spot-limit":
      return "This room has no limit on songs, so there is no spot to buy.";
    case "duels-off":
      return "The host switched song duels off.";
    case "nothing-after":
      return "No song waits after yours to duel with.";
    case "duel-already-called":
      return "A duel for this song is already on its way.";
    case "duel-too-late":
      return "Too late for a duel in this song. Try again when the next one starts.";
    case "not-your-track":
      return "Points only work on your own songs.";
    case "duel-closed":
      return "That duel is over.";
    case "not-in-the-duel":
      return "That song isn't in this duel.";
    case "lined-up":
      return "That song plays next and stays as it is.";
    default:
      return null;
  }
}

/** Why a spend or a pick was refused, in words for the member. */
export function spendRefusal(error: unknown): string {
  return whyNot(codeOf(error), {}) ?? refusal(error);
}

/**
 * Why an offer cannot be bought now: for `track` when it takes one, or at
 * all. Null when it can.
 */
export function offerProblem(offer: Offer, have: number, waiting: Waiting | null): string | null {
  const takesTrack = offer.what !== "extraSpot";
  if (takesTrack ? waiting !== null && offer.tracks.includes(waiting.track.id) : offer.available) {
    return null;
  }
  if (!offer.available) {
    return (
      whyNot(offer.whyNot, { price: offer.price, have, againAtMs: offer.againAtMs }) ??
      "That can't be bought right now."
    );
  }
  // It can be bought, but not for this song.
  if (waiting === null) {
    return "Choose one of your songs first.";
  }
  if (offer.what === "duel") {
    return waiting.tags.includes("duelCalled") || waiting.tags.includes("inDuel")
      ? "A duel for this song is already on its way."
      : "No song waits after this one to duel with.";
  }
  if (offer.what === "shield" && waiting.shieldedUntilMs !== null) {
    return `This song is already shielded until ${timeOfDay(waiting.shieldedUntilMs)}.`;
  }
  if (offer.what === "cutTheLine" && waiting.tags.includes("cutTheLine")) {
    return "This song already cut the line.";
  }
  return "That can't be bought for this song right now.";
}

/** Whether a spend of this kind, for this track, waits for the player's answer. */
export function isPending(shop: Shop, what: Buy, track: string | null): boolean {
  return shop.pending.some((spend) => spend.what === what && spend.track === track);
}

/** The points this member promised to spends that still wait. */
export function promised(shop: Shop): number {
  return shop.pending.reduce((sum, spend) => sum + spend.price, 0);
}

type Mark = {
  key: Tag | "linedUp";
  label: string;
  icon: IconName;
  /** Bought with points, or about a duel. */
  bought: boolean;
};

/** A mark on a waiting song, as a small label. Two at most: the most telling first. */
export function marksOf(waiting: Pick<Waiting, "tags" | "boost" | "shieldedUntilMs" | "linedUp">): Mark[] {
  const order: readonly Tag[] = ["inDuel", "cutTheLine", "duelWinner", "duelCalled", "shielded", "boosted"];
  // The speaker already has this song as its next one, so votes no longer move it.
  const fixed: Mark[] =
    waiting.linedUp === true ? [{ key: "linedUp", label: "plays next", icon: "lock", bought: false }] : [];
  const tagged = order
    .filter((tag) => waiting.tags.includes(tag))
    .map((tag): Mark => {
      switch (tag) {
        case "inDuel":
          return { key: tag, label: "in the duel", icon: "zap", bought: false };
        case "cutTheLine":
          return { key: tag, label: "cut the line", icon: "fast-forward", bought: true };
        case "duelWinner":
          return { key: tag, label: "won the duel", icon: "award", bought: false };
        case "duelCalled":
          return { key: tag, label: "duel called", icon: "zap", bought: false };
        case "shielded":
          return {
            key: tag,
            label:
              waiting.shieldedUntilMs === null ? "shielded" : `shielded until ${timeOfDay(waiting.shieldedUntilMs)}`,
            icon: "lock",
            bought: true,
          };
        case "boosted":
          return { key: tag, label: `boost +${waiting.boost}`, icon: "trending-up", bought: true };
      }
    });
  return [...fixed, ...tagged].slice(0, 2);
}

/** When the next duel comes, for the strip above the queue. */
export function duelComing(
  coming: { afterTracks: number; calledByName: string | null },
  playing: boolean,
): { title: string; note: string } | null {
  const when =
    coming.afterTracks <= 0
      ? "at the end of this song"
      : coming.afterTracks === 1
        ? "after the next song"
        : `in ${coming.afterTracks} songs`;
  if (coming.calledByName !== null) {
    return {
      title: `${personName(coming.calledByName)} called a song duel`,
      note: playing ? when : "when the music plays",
    };
  }
  if (!playing) {
    return null;
  }
  return { title: `Song duel ${when}`, note: coming.afterTracks <= 0 ? "get ready" : "" };
}

/** How a decided duel ended: "8 votes to 4 · plays next". */
export function duelOutcome(duel: Duel): { winner: Duel["a"] | null; line: string } {
  const { a, b } = duel;
  const winner = duel.winner === a.track.id ? a : duel.winner === b.track.id ? b : null;
  if (winner !== null) {
    const loser = winner === a ? b : a;
    return {
      winner,
      line: `${winner.votes} ${winner.votes === 1 ? "vote" : "votes"} to ${loser.votes} · plays next`,
    };
  }
  if (a.votes === b.votes) {
    return {
      winner: null,
      line:
        a.votes === 0
          ? "Nobody picked. The queue stays as it was."
          : `${a.votes} ${a.votes === 1 ? "vote" : "votes"} each. The queue stays as it was.`,
    };
  }
  return { winner: null, line: "One of the songs left the queue. Nothing changes." };
}
