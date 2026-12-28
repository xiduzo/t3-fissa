import { Pressable, StyleSheet, View } from "react-native";

import { Text } from "@/components/Text";
import { font, radius, useColors } from "@/lib/theme";

import { points as count } from "./words";

interface Props {
  points: number;
  /** A tap opens what points buy. Without it the pill only shows the balance. */
  onPress?: () => void;
}

/** The member's points, as a coin and a number. */
export function PointsPill({ points, onPress }: Props) {
  const color = useColors();
  const pill = (
    <View style={[styles.pill, { backgroundColor: color.warning }]}>
      <View style={[styles.coin, { backgroundColor: color.onAccent }]}>
        <Text style={[styles.letter, { color: color.warning }]}>F</Text>
      </View>
      <Text style={[styles.number, { color: color.onAccent }]}>{points}</Text>
    </View>
  );
  if (onPress === undefined) {
    return (
      <View accessibilityLabel={`You have ${count(points)}`} accessible>
        {pill}
      </View>
    );
  }
  return (
    <Pressable
      accessibilityHint="Shows what your points buy"
      accessibilityLabel={`You have ${count(points)}`}
      accessibilityRole="button"
      hitSlop={8}
      onPress={onPress}
      style={({ pressed }) => pressed && styles.pressed}
    >
      {pill}
    </Pressable>
  );
}

const styles = StyleSheet.create({
  pill: {
    flexDirection: "row",
    alignItems: "center",
    gap: 6,
    height: 30,
    borderRadius: radius.pill,
    paddingLeft: 6,
    paddingRight: 11,
  },
  coin: { width: 18, height: 18, borderRadius: 9, alignItems: "center", justifyContent: "center" },
  letter: { fontFamily: font.bold, fontSize: 10, lineHeight: 12 },
  number: { fontFamily: font.bold, fontSize: 13, lineHeight: 16, fontVariant: ["tabular-nums"] },
  pressed: { opacity: 0.7 },
});
