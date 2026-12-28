import { Pressable, StyleSheet, View } from "react-native";

import { Icon, type IconName } from "@/components/Icon";
import { Text } from "@/components/Text";
import { radius, useColors } from "@/lib/theme";

interface Props {
  icon: IconName;
  label: string;
  /** What choosing it does. */
  hint: string;
  chosen: boolean;
  onPress: () => void;
  /** `problem` is for a choice that stops something at once. */
  tone?: "accent" | "problem";
}

/** One of a few ways to go, of which one is chosen. Put them in a `radiogroup`. */
export function Choice({ icon, label, hint, chosen, onPress, tone = "accent" }: Props) {
  const color = useColors();
  return (
    <Pressable
      accessibilityHint={hint}
      accessibilityLabel={label}
      accessibilityRole="radio"
      accessibilityState={{ checked: chosen }}
      onPress={onPress}
      style={({ pressed }) => [
        styles.choice,
        { borderColor: chosen ? color.tintLine : "transparent" },
        chosen && { backgroundColor: color.tint },
        pressed && styles.pressed,
      ]}
    >
      <Icon color={tone === "problem" ? color.problem : color.accent} name={icon} size={22} />
      <View style={styles.text}>
        <Text variant="item" style={styles.label}>
          {label}
        </Text>
        <Text tone="muted" variant="small">
          {hint}
        </Text>
      </View>
      <Icon color={chosen ? color.accent : color.faint} name={chosen ? "check-circle" : "circle"} size={20} />
    </Pressable>
  );
}

const styles = StyleSheet.create({
  choice: {
    flexDirection: "row",
    alignItems: "center",
    gap: 14,
    minHeight: 64,
    borderRadius: radius.l,
    borderWidth: 1,
    paddingHorizontal: 14,
    paddingVertical: 12,
  },
  text: { flex: 1, gap: 4 },
  label: { fontSize: 16, lineHeight: 19 },
  pressed: { opacity: 0.7 },
});
