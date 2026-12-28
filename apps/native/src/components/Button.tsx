import { ActivityIndicator, Pressable, StyleSheet, View } from "react-native";

import { type Colors, radius, space, type, useColors } from "@/lib/theme";

import { Icon, type IconName } from "./Icon";
import { useOnLight } from "./Surface";
import { Text } from "./Text";

interface Props {
  title: string;
  onPress: () => void;
  /**
   * `primary`: the one main action, a filled pill. `outline`: a second
   * choice of equal weight. `quiet`: a soft filled pill. `ghost`: text only.
   */
  kind?: "primary" | "outline" | "quiet" | "ghost";
  /** `large` fills the width. `small` is as wide as its text. */
  size?: "large" | "small";
  /** `problem` is for a destructive or urgent action. */
  tone?: "accent" | "problem";
  icon?: IconName;
  busy?: boolean;
  disabled?: boolean;
  /** What it does, for a screen reader, when the title alone does not say: "Add Levitating". */
  label?: string;
}

function paint(color: Colors, kind: NonNullable<Props["kind"]>, tone: "accent" | "problem", onLight: boolean) {
  const main = tone === "problem" ? color.problem : onLight ? color.onLight : color.accent;
  const onMain = onLight && tone !== "problem" ? color.light : color.onAccent;
  const plain = onLight ? color.onLight : color.text;
  switch (kind) {
    case "primary":
      return { fill: main, line: "transparent", ink: onMain };
    case "outline":
      return { fill: "transparent", line: main, ink: plain };
    case "quiet":
      return { fill: onLight ? color.lineOnLight : color.raised, line: "transparent", ink: plain };
    case "ghost":
      return { fill: "transparent", line: "transparent", ink: tone === "problem" ? color.problem : plain };
  }
}

export function Button({
  title,
  onPress,
  kind = "primary",
  size = "large",
  tone = "accent",
  icon,
  busy = false,
  disabled = false,
  label,
}: Props) {
  const color = useColors();
  const onLight = useOnLight();
  const { fill, line, ink } = paint(color, kind, tone, onLight);
  const large = size === "large";
  return (
    <Pressable
      accessibilityLabel={label}
      accessibilityRole="button"
      accessibilityState={{ busy, disabled: disabled || busy }}
      disabled={disabled || busy}
      hitSlop={large ? 0 : 8}
      onPress={onPress}
      style={({ pressed }) => [
        styles.button,
        large ? styles.large : styles.small,
        kind === "ghost" && large && styles.ghost,
        { backgroundColor: fill, borderColor: line },
        pressed && styles.pressed,
        disabled && styles.disabled,
      ]}
    >
      {busy ? (
        <ActivityIndicator color={ink} />
      ) : (
        <View style={[styles.content, { gap: large ? 10 : 4 }]}>
          {icon !== undefined && <Icon name={icon} size={large ? 20 : 14} color={ink} />}
          <Text numberOfLines={1} style={[large ? type.button : type.captionStrong, { color: ink }]}>
            {title}
          </Text>
        </View>
      )}
    </Pressable>
  );
}

const styles = StyleSheet.create({
  button: {
    borderRadius: radius.pill,
    borderWidth: 1.5,
    alignItems: "center",
    justifyContent: "center",
  },
  large: { minHeight: 57, paddingHorizontal: space.l, alignSelf: "stretch" },
  small: { minHeight: 31, paddingHorizontal: 12, alignSelf: "flex-start" },
  ghost: { minHeight: 44 },
  content: { flexDirection: "row", alignItems: "center" },
  pressed: { opacity: 0.75 },
  disabled: { opacity: 0.4 },
});
