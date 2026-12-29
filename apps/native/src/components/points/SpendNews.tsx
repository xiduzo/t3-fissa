import type { Spend } from "fissa-node";
import { useState } from "react";

import { Avatar } from "@/components/Avatar";
import { Banner } from "@/components/Banner";
import { personName } from "@/lib/format";

import { spendNews } from "./words";

/** A spend is news for this long after this device first sees it. */
const NEWS_MS = 30_000;

/**
 * The newest spend, for a short while after this device first sees it. What
 * was already spent when the screen opened is not news. `spends` is null
 * until the party is there; `now` is the time on a timer.
 */
export function useNewSpend(spends: readonly Spend[] | null, now: number): Spend | null {
  // Undefined until the first look at the party: what is there then is old.
  const [known, setKnown] = useState<string | null | undefined>(undefined);
  const [fresh, setFresh] = useState<{ id: string; sinceMs: number } | null>(null);
  const newest = spends?.[0] ?? null;
  if (spends !== null) {
    const id = newest?.id ?? null;
    if (known === undefined) {
      setKnown(id);
    } else if (id !== known) {
      setKnown(id);
      setFresh(id === null ? null : { id, sinceMs: now });
    }
  }
  return newest !== null && fresh !== null && newest.id === fresh.id && now - fresh.sinceMs < NEWS_MS ? newest : null;
}

/** "Noor spent 40 points to cut the line with Borrowed Bicycle": every spend is shown to everyone. */
export function SpendNews({ spend }: { spend: Spend }) {
  return (
    <Banner kind="light" title={spendNews(spend)}>
      <Avatar name={spend.byMe ? "You" : personName(spend.byName)} size={36} />
    </Banner>
  );
}
