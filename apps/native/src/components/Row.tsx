import type { ReactNode } from "react";
import { Pressable, StyleSheet, View } from "react-native";

import { useColors } from "@/lib/theme";

import { Icon, type IconName } from "./Icon";
import { useOnLight } from "./Surface";
import { Text } from "./Text";

interface Props {
  label: string;
  /** A second line under the label. */
  hint?: string;
  icon?: IconName;
  /**
   * `plain`: a small accent icon, as in Room rules. `circle`: the icon in a
   * soft circle, as a step still to do. `filled`: in an accent circle, as a
   * step that is done.
   */
  iconKind?: "plain" | "circle" | "filled";
  /** A value at the right end, with a chevron when the row can be pressed. */
  value?: string;
  /** Anything at the right end: a `Toggle`, a `Stepper`, a check mark. */
  right?: ReactNode;
  onPress?: () => void;
  /** A hairline under the row. Default true: pass false for the last row of a card. */
  divider?: boolean;
  /** Greyed out: not available, or not yet. */
  dim?: boolean;
  /** Larger label, for a list of choices or steps rather than settings. */
  large?: boolean;
}

/** One line of a settings card or a list of choices. */
export function Row({
  label,
  hint,
  icon,
  iconKind = "plain",
  value,
  right,
  onPress,
  divider = true,
  dim = false,
  large = false,
}: Props) {
  const color = useColors();
  const onLight = useOnLight();
  const line = onLight ? color.lineOnLight : "#FFFFFF10";
  const lead =
    icon === undefined ? null : iconKind === "plain" ? (
      <Icon name={icon} size={large ? 20 : 18} color={onLight ? color.onLight : color.accent} />
    ) : (
      <View style={[styles.circle, { backgroundColor: iconKind === "filled" ? color.accent : color.raised }]}>
        <Icon name={icon} size={18} color={iconKind === "filled" ? color.onAccent : color.accent} />
      </View>
    );
  const content = (
    <View
      style={[
        styles.row,
        { gap: iconKind === "plain" ? 12 : 14 },
        divider && { borderBottomWidth: 1, borderBottomColor: line },
        dim && styles.dim,
      ]}
    >
      {lead}
      <View style={[styles.text, large && { gap: 4 }]}>
        <Text numberOfLines={1} variant={large ? "item" : "label"} style={large && { fontSize: 16, lineHeight: 19 }}>
          {label}
        </Text>
        {hint !== undefined && (
          <Text variant={large ? "small" : "caption"} tone="muted">
            {hint}
          </Text>
        )}
      </View>
      {value !== undefined && (
        <Text numberOfLines={1} variant="strong" tone="muted" style={styles.value}>
          {value}
        </Text>
      )}
      {right}
      {onPress !== undefined && right === undefined && (
        <Icon name="chevron-right" size={16} color={onLight ? color.onLightMuted : color.faint} />
      )}
    </View>
  );
  if (onPress === undefined) return content;
  return (
    <Pressable
      accessibilityRole="button"
      accessibilityState={{ disabled: dim }}
      disabled={dim}
      onPress={onPress}
      style={({ pressed }) => pressed && styles.pressed}
    >
      {content}
    </Pressable>
  );
}

const styles = StyleSheet.create({
  row: { flexDirection: "row", alignItems: "center", paddingVertical: 12, minHeight: 44 },
  circle: { width: 40, height: 40, borderRadius: 20, alignItems: "center", justifyContent: "center" },
  text: { flex: 1, gap: 2 },
  value: { fontFamily: "Inter_400Regular", maxWidth: "45%" },
  dim: { opacity: 0.45 },
  pressed: { opacity: 0.7 },
});
