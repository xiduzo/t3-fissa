import { Pressable, StyleSheet } from "react-native";

import { useColors } from "@/lib/theme";

import { Icon, type IconName } from "./Icon";
import { useOnLight } from "./Surface";

interface Props {
  icon: IconName;
  /** What it does, for a screen reader. */
  label: string;
  onPress: () => void;
  /**
   * `plain`: only the icon. `filled`: on the accent colour, for something
   * that is on or chosen. `outline`: an accent ring, for something to turn on.
   * `soft`: on a faint fill.
   */
  kind?: "plain" | "filled" | "outline" | "soft";
  /** Width and height of the button. The icon is half of it. */
  size?: number;
  /** Whether it is on, for a screen reader. */
  selected?: boolean;
  disabled?: boolean;
}

/** A round button with only an icon: a vote arrow, a close cross, an add toggle. */
export function IconButton({ icon, label, onPress, kind = "plain", size = 36, selected, disabled = false }: Props) {
  const color = useColors();
  const onLight = useOnLight();
  const plain = onLight ? color.onLight : color.text;
  const ink = kind === "filled" ? color.onAccent : kind === "outline" ? color.accent : plain;
  return (
    <Pressable
      accessibilityLabel={label}
      accessibilityRole="button"
      accessibilityState={{ selected, disabled }}
      disabled={disabled}
      hitSlop={Math.max(0, (44 - size) / 2)}
      onPress={onPress}
      style={({ pressed }) => [
        styles.button,
        { width: size, height: size },
        kind === "filled" && { backgroundColor: color.accent },
        kind === "outline" && { borderWidth: 1.5, borderColor: color.accent },
        kind === "soft" && { backgroundColor: onLight ? color.lineOnLight : color.raised },
        (pressed || disabled) && styles.dim,
      ]}
    >
      <Icon name={icon} size={Math.round(size / 2)} color={ink} />
    </Pressable>
  );
}

const styles = StyleSheet.create({
  button: { borderRadius: 999, alignItems: "center", justifyContent: "center" },
  dim: { opacity: 0.5 },
});
