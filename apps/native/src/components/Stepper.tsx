import { StyleSheet, View } from "react-native";

import { useColors } from "@/lib/theme";

import { IconButton } from "./IconButton";
import { useOnLight } from "./Surface";
import { Text } from "./Text";

interface Props {
  value: number;
  onChange: (value: number) => void;
  /** What is counted, for a screen reader: "Songs per person". */
  label: string;
  min?: number;
  max?: number;
  step?: number;
  /** How the value is shown. Default: the number, with a real minus sign. */
  format?: (value: number) => string;
  disabled?: boolean;
}

/** A number with a minus and a plus. */
export function Stepper({
  value,
  onChange,
  label,
  min = Number.NEGATIVE_INFINITY,
  max = Number.POSITIVE_INFINITY,
  step = 1,
  format = (count) => (count < 0 ? `−${-count}` : String(count)),
  disabled = false,
}: Props) {
  const color = useColors();
  const onLight = useOnLight();
  return (
    <View
      accessibilityLabel={label}
      accessibilityRole="adjustable"
      accessibilityValue={{ text: format(value) }}
      style={[styles.stepper, { backgroundColor: onLight ? color.lineOnLight : "#FFFFFF12" }, disabled && styles.dim]}
    >
      <IconButton
        disabled={disabled || value - step < min}
        icon="minus"
        label={`Less: ${label}`}
        onPress={() => onChange(value - step)}
        size={28}
      />
      <Text variant="item" style={styles.value}>
        {format(value)}
      </Text>
      <IconButton
        disabled={disabled || value + step > max}
        icon="plus"
        label={`More: ${label}`}
        onPress={() => onChange(value + step)}
        size={28}
      />
    </View>
  );
}

const styles = StyleSheet.create({
  stepper: { flexDirection: "row", alignItems: "center", gap: 4, borderRadius: 999, padding: 3 },
  value: { minWidth: 28, textAlign: "center", fontVariant: ["tabular-nums"] },
  dim: { opacity: 0.5 },
});
