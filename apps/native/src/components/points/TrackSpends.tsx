import * as fissa from "fissa-node";
import { useState } from "react";
import { StyleSheet, View } from "react-native";

import { Button } from "@/components/Button";
import { Text } from "@/components/Text";
import { ask } from "@/lib/ask";
import { act } from "@/lib/party";
import { useColors } from "@/lib/theme";

import { buyWords, isPending, offerProblem, points as count, spendRefusal } from "./words";

/** What points buy for one song, in the order of the list of offers. */
const FOR_A_SONG: readonly fissa.Buy[] = ["boost", "cutTheLine", "duel", "shield"];

/** Asks before the one spend that is not cheap. */
export function askToCut(song: string, price: number, have: number, onYes: () => void) {
  void ask({
    title: "Cut the line?",
    body: `${song} plays right after this song. That costs ${count(price)} of your ${have}, and you can do it once an hour.`,
    yes: `Cut the line · ${price}`,
    no: "Not now",
  }).then((yes) => yes && onYes());
}

interface Props {
  /** One of the member's own waiting songs. */
  waiting: fissa.Waiting;
  shop: fissa.Shop;
  /** The member's points. */
  points: number;
}

/**
 * What the member's points can do for one of their songs: boost it, cut the
 * line, call a duel, shield it. A tap buys; cutting the line asks first. One
 * that cannot be bought is shown plain, and says why when tapped.
 */
export function TrackSpends({ waiting, shop, points }: Props) {
  const color = useColors();
  const [busy, setBusy] = useState<fissa.Buy | null>(null);
  const [said, setSaid] = useState<{ text: string; problem: boolean } | null>(null);
  const { track } = waiting;

  const buy = (what: fissa.Buy) => {
    setSaid(null);
    setBusy(what);
    act(() => fissa.spend(what, track.id))
      .catch((error: unknown) => setSaid({ text: spendRefusal(error), problem: true }))
      .finally(() => setBusy(null));
  };

  const offers = FOR_A_SONG.flatMap((what) => shop.offers.filter((offer) => offer.what === what));
  if (offers.length === 0) {
    return null;
  }
  const waits = offers.some((offer) => isPending(shop, offer.what, track.id));
  const someOff = offers.some((offer) => offerProblem(offer, points, waiting) !== null);

  return (
    <View style={[styles.all, { borderTopColor: color.line }]}>
      <View style={styles.head}>
        <Text accessibilityRole="header" tone="faint" variant="overline">
          Use your points
        </Text>
        <Text tone="muted" variant="caption">
          You have {points}
        </Text>
      </View>
      <View style={styles.buttons}>
        {offers.map((offer) => {
          const { title, icon } = buyWords(offer.what);
          const pending = isPending(shop, offer.what, track.id);
          const problem = offerProblem(offer, points, waiting);
          return (
            <Button
              busy={busy === offer.what}
              disabled={busy !== null && busy !== offer.what}
              icon={pending ? "clock" : icon}
              key={offer.what}
              kind={problem === null ? "quiet" : "ghost"}
              label={
                `${title} ${track.name} for ${count(offer.price)}` +
                (pending ? ", one is on its way" : "") +
                (problem === null ? "" : ", not available now")
              }
              onPress={() => {
                if (problem !== null) {
                  setSaid({ text: `${title}: ${problem}`, problem: false });
                } else if (offer.what === "cutTheLine") {
                  setSaid(null);
                  askToCut(track.name, offer.price, points, () => buy("cutTheLine"));
                } else {
                  buy(offer.what);
                }
              }}
              size="small"
              title={`${title} · ${offer.price}`}
            />
          );
        })}
      </View>
      {said !== null ? (
        <Text accessibilityRole="alert" tone={said.problem ? "problem" : "muted"} variant="caption">
          {said.text}
        </Text>
      ) : (
        <Text tone="muted" variant="caption">
          {waits
            ? "On its way: your points go when the phone that plays the music says yes."
            : someOff
              ? "The plain ones can't be bought for this song now. Tap one to read why."
              : "A tap spends the points."}
        </Text>
      )}
    </View>
  );
}

const styles = StyleSheet.create({
  all: { gap: 10, borderTopWidth: 1, paddingTop: 16 },
  head: { flexDirection: "row", alignItems: "baseline", justifyContent: "space-between", gap: 12 },
  buttons: { flexDirection: "row", flexWrap: "wrap", gap: 8 },
});
