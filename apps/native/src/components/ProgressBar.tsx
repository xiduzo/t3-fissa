import { StyleSheet, View } from "react-native";

import { useColors } from "@/lib/theme";

import { useOnLight } from "./Surface";

interface Props {
  /** How far along, from 0 to 1. */
  value: number;
  /**
   * Draws this many separate pieces instead of one bar, filled up to
   * `value`: the member's spots this hour.
   */
  segments?: number;
  height?: number;
  /** What it measures, for a screen reader: "1:12 of 3:38". */
  label?: string;
}

export function ProgressBar({ value, segments, height = 4, label }: Props) {
  const color = useColors();
  const onLight = useOnLight();
  const part = Math.min(Math.max(value, 0), 1);
  const rest = onLight ? color.lineOnLight : "#FFFFFF30";
  const done = onLight ? color.onLight : color.accent;
  const shape = { height, borderRadius: height / 2 };

  if (segments !== undefined) {
    const filled = Math.round(part * segments);
    return (
      <View accessibilityLabel={label} accessibilityRole="progressbar" style={styles.segments}>
        {Array.from({ length: segments }, (_, at) => (
          <View key={at} style={[styles.fill, shape, { backgroundColor: at < filled ? done : rest }]} />
        ))}
      </View>
    );
  }
  return (
    <View
      accessibilityLabel={label}
      accessibilityRole="progressbar"
      accessibilityValue={{ min: 0, max: 100, now: Math.round(part * 100) }}
      style={[styles.bar, shape, { backgroundColor: rest }]}
    >
      <View style={[shape, { width: `${part * 100}%`, backgroundColor: done }]} />
    </View>
  );
}

const styles = StyleSheet.create({
  bar: { alignSelf: "stretch", overflow: "hidden" },
  segments: { alignSelf: "stretch", flexDirection: "row", gap: 6 },
  fill: { flex: 1 },
});
