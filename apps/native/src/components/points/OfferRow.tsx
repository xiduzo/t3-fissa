import type { Offer } from "fissa-node";
import { StyleSheet, View } from "react-native";

import { Row } from "@/components/Row";
import { Text } from "@/components/Text";
import { radius, useColors } from "@/lib/theme";

import { buyWords } from "./words";

interface Props {
  offer: Offer;
  chosen: boolean;
  onChoose: () => void;
  /** It cannot be bought now. It can still be chosen, to read why. */
  off: boolean;
  /** A spend of this kind waits for the player's answer. */
  pending: boolean;
}

/** One thing points buy, as one of a list to choose from. */
export function OfferRow({ offer, chosen, onChoose, off, pending }: Props) {
  const color = useColors();
  const { title, icon, line } = buyWords(offer.what);
  return (
    <View
      style={[
        styles.row,
        chosen && { backgroundColor: color.raised, borderColor: color.warning },
        off && !chosen && styles.off,
      ]}
    >
      <Row
        divider={false}
        hint={pending ? "On its way: waiting for the music" : line}
        icon={pending ? "clock" : icon}
        iconKind="circle"
        label={title}
        large
        onPress={onChoose}
        right={
          <Text
            accessibilityLabel={`${offer.price} points`}
            variant="subhead"
            style={[styles.numbers, { color: color.warning }]}
          >
            {offer.price}
          </Text>
        }
      />
    </View>
  );
}

const styles = StyleSheet.create({
  row: { borderRadius: radius.l, borderWidth: 1.5, borderColor: "transparent", paddingHorizontal: 12 },
  numbers: { fontVariant: ["tabular-nums"] },
  off: { opacity: 0.45 },
});
