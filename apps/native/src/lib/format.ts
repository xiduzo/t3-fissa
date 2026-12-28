// Words and numbers the screens share, so every screen says them the same way.

import type { View } from "fissa-node";
import { useEffect, useState } from "react";

/** The time now, in ms since 1970, updated on a timer. For countdowns. */
export function useNow(everyMs = 1000): number {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), everyMs);
    return () => clearInterval(timer);
  }, [everyMs]);
  return now;
}

/** A member's name, or a stand-in for one who did not say it. */
export function personName(name: string): string {
  return name === "" ? "Someone" : name;
}

/** What to call the party: the host's name for it, or one made from theirs. */
export function partyName(view: Pick<View, "name" | "host">): string {
  if (view.name !== "") {
    return view.name;
  }
  const host = view.host?.name ?? "";
  return host === "" ? "A fissa" : `${host}'s fissa`;
}

/** A length of time as on a track: "3:07". */
export function clock(ms: number): string {
  const seconds = Math.max(0, Math.floor(ms / 1000));
  return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`;
}

/** How long until a moment, said loosely: "now", "in a minute", "in about 5 min". */
export function until(atMs: number, now: number): string {
  const minutes = Math.round((atMs - now) / 60_000);
  if (minutes <= 0) {
    return "now";
  }
  if (minutes === 1) {
    return "in a minute";
  }
  return minutes < 60 ? `in about ${minutes} min` : "in over an hour";
}

/** A clock time: "00:12". */
export function timeOfDay(atMs: number): string {
  const at = new Date(atMs);
  return `${String(at.getHours()).padStart(2, "0")}:${String(at.getMinutes()).padStart(2, "0")}`;
}

/** The queue in a line: "18 songs · 54 min". */
export function queueLength(queue: View["queue"]): string {
  const minutes = Math.round(queue.reduce((sum, waiting) => sum + waiting.track.durationMs, 0) / 60_000);
  const songs = queue.length === 1 ? "1 song" : `${queue.length} songs`;
  return `${songs} · ${minutes} min`;
}

/** How far a track is, from 0 to 1, on this device's clock. */
export function progress(startedAtMs: number, durationMs: number, now: number): number {
  if (durationMs <= 0) {
    return 0;
  }
  return Math.min(1, Math.max(0, (now - startedAtMs) / durationMs));
}
