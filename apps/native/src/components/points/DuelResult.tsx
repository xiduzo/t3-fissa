import type { Duel, Duels } from "fissa-node";
import { useEffect, useState } from "react";
import { StyleSheet, View } from "react-native";

import { Cover } from "@/components/Cover";
import { Icon } from "@/components/Icon";
import { ProgressBar } from "@/components/ProgressBar";
import { OnLight } from "@/components/Surface";
import { Text } from "@/components/Text";
import { radius, useColors } from "@/lib/theme";

import { duelOutcome } from "./words";

/** How long the result of a duel stays on the screen. */
const RESULT_MS = 12_000;

/**
 * The duel that was just decided, for a short while after this device first
 * sees its result. A duel that was already over when the screen opened is not
 * news.
 */
export function useDuelResult(duels: Duels | null): Duel | null {
  const last = duels?.last ?? null;
  // Undefined until the first look at the party: what is there then is old.
  const [known, setKnown] = useState<string | null | undefined>(undefined);
  const [shown, setShown] = useState<string | null>(null);
  if (duels !== null) {
    const id = last?.id ?? null;
    if (known === undefined) {
      setKnown(id);
    } else if (id !== known) {
      setKnown(id);
      setShown(id);
    }
  }
  useEffect(() => {
    if (shown === null) {
      return;
    }
    const timer = setTimeout(() => setShown(null), RESULT_MS);
    return () => clearTimeout(timer);
  }, [shown]);
  return last !== null && last.id === shown && duels?.open == null ? last : null;
}

interface Props {
  duel: Duel;
  /** How many duels in a row this member picked the winner of. */
  streak: number;
  /** Width of the winner's cover. Default 148. */
  cover?: number;
}

/** "The room picked": the winner of a duel, the count, and the member's streak. */
export function DuelResult({ duel, streak, cover = 148 }: Props) {
  const color = useColors();
  const { winner, line } = duelOutcome(duel);
  const won = winner !== null && duel.myPick === winner.track.id;
  const total = duel.a.votes + duel.b.votes;
  const said =
    winner === null
      ? `The duel had no winner. ${line}`
      : `The room picked ${winner.track.name}. ${line}.` +
        (won && streak > 1 ? ` You've picked the winner ${streak} duels in a row.` : "");

  return (
    <OnLight>
      <View
        accessibilityLabel={said}
        accessibilityLiveRegion="polite"
        accessible
        style={[styles.card, { backgroundColor: color.accent }]}
      >
        <Text variant="overline">{winner === null ? "The room couldn't pick" : "The room picked"}</Text>
        {winner === null ? (
          <>
            <View style={styles.pair}>
              <Cover radius={radius.l} size={cover * 0.6} uri={duel.a.track.image} />
              <Cover radius={radius.l} size={cover * 0.6} uri={duel.b.track.image} />
            </View>
            <Text center numberOfLines={2} variant="display">
              {duel.a.votes === duel.b.votes ? "It's a tie" : "No winner"}
            </Text>
            <Text center tone="muted">
              {line}
            </Text>
          </>
        ) : (
          <>
            <View style={styles.shadow}>
              <Cover radius={radius.xxl} size={cover} uri={winner.track.image} />
            </View>
            <Text center numberOfLines={2} variant="display">
              {winner.track.name}
            </Text>
            <Text center tone="muted">
              {line}
            </Text>
            {total > 0 && (
              <ProgressBar height={8} label={`${winner.votes} of ${total} picks`} value={winner.votes / total} />
            )}
            {won && streak > 1 && (
              <View style={[styles.streak, { backgroundColor: color.onLight }]}>
                <Icon color={color.accent} name="zap" size={16} />
                <Text numberOfLines={2} variant="strong" style={[styles.shrink, { color: color.light }]}>
                  You've picked the winner {streak} duels in a row
                </Text>
              </View>
            )}
          </>
        )}
      </View>
    </OnLight>
  );
}

const styles = StyleSheet.create({
  card: { alignItems: "center", gap: 12, borderRadius: radius.xxl, paddingVertical: 24, paddingHorizontal: 20 },
  pair: { flexDirection: "row", gap: 12 },
  shadow: { borderRadius: radius.xxl, boxShadow: "0 12px 28px rgba(0, 0, 0, 0.35)" },
  streak: {
    flexDirection: "row",
    alignItems: "center",
    gap: 8,
    borderRadius: radius.pill,
    paddingHorizontal: 16,
    paddingVertical: 10,
  },
  shrink: { flexShrink: 1 },
});
