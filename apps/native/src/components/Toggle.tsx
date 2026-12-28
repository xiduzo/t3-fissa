import { Pressable, StyleSheet, View } from "react-native";

import { useColors } from "@/lib/theme";

import { useOnLight } from "./Surface";

interface Props {
  value: boolean;
  onChange: (value: boolean) => void;
  /** What it switches, for a screen reader. */
  label: string;
  disabled?: boolean;
}

/** An on/off switch. */
export function Toggle({ value, onChange, label, disabled = false }: Props) {
  const color = useColors();
  const onLight = useOnLight();
  const track = onLight
    ? value
      ? color.onLight
      : `${color.onLight}30`
    : value
      ? color.accent
      : "#FFFFFF24";
  const knob = onLight && value ? color.light : "#FFFFFF";
  return (
    <Pressable
      accessibilityLabel={label}
      accessibilityRole="switch"
      accessibilityState={{ checked: value, disabled }}
      disabled={disabled}
      hitSlop={8}
      onPress={() => onChange(!value)}
      style={[styles.track, { backgroundColor: track, alignItems: value ? "flex-end" : "flex-start" }, disabled && styles.dim]}
    >
      <View style={[styles.knob, { backgroundColor: knob }]} />
    </Pressable>
  );
}

const styles = StyleSheet.create({
  track: { width: 48, height: 28, borderRadius: 14, padding: 3, justifyContent: "center" },
  knob: { width: 22, height: 22, borderRadius: 11 },
  dim: { opacity: 0.5 },
});
