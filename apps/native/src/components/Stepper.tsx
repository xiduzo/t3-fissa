import { MenuView } from "@expo/ui/community/menu";
import { StyleSheet, View } from "react-native";

import { useColors } from "@/lib/theme";

import { Icon } from "./Icon";
import { useOnLight } from "./Surface";
import { Text } from "./Text";

interface Props {
  value: number;
  onChange: (value: number) => void;
  /** What is counted, for a screen reader: "Songs per person". */
  label: string;
  min: number;
  max: number;
  step?: number;
  /** How a value is shown. Default: the number, with a real minus sign. */
  format?: (value: number) => string;
  disabled?: boolean;
}

/** A number, chosen from the platform's menu of the values from `min` to `max`. */
export function Stepper({
  value,
  onChange,
  label,
  min,
  max,
  step = 1,
  format = (count) => (count < 0 ? `\u2212${-count}` : String(count)),
  disabled = false,
}: Props) {
  const color = useColors();
  const onLight = useOnLight();
  const values: number[] = [];
  for (let at = min; at <= max; at += step) {
    values.push(at);
  }
  const shown = (
    <View
      accessibilityLabel={`${label}: ${format(value)}`}
      accessibilityRole="button"
      accessibilityState={{ disabled }}
      style={[styles.value, { backgroundColor: onLight ? color.lineOnLight : color.raised }, disabled && styles.dim]}
    >
      <Text variant="item" style={styles.number}>
        {format(value)}
      </Text>
      <Icon name="chevron-down" size={16} />
    </View>
  );
  if (disabled) {
    return shown;
  }
  return (
    <MenuView
      actions={values.map((each) => ({
        id: String(each),
        title: format(each),
        state: each === value ? "on" : "off",
      }))}
      colorScheme={onLight ? "light" : "dark"}
      onPressAction={({ nativeEvent }) => onChange(Number(nativeEvent.event))}
      title={label}
    >
      {shown}
    </MenuView>
  );
}

const styles = StyleSheet.create({
  value: { flexDirection: "row", alignItems: "center", gap: 6, borderRadius: 999, paddingVertical: 8, paddingHorizontal: 14 },
  number: { minWidth: 20, textAlign: "center", fontVariant: ["tabular-nums"] },
  dim: { opacity: 0.5 },
});
