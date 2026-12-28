import { ActivityIndicator, Pressable, StyleSheet, Text } from "react-native";

import { type Colors, space, useColors, useStyles } from "@/lib/theme";

interface Props {
  title: string;
  onPress: () => void;
  kind?: "primary" | "quiet";
  busy?: boolean;
  disabled?: boolean;
}

export function Button({ title, onPress, kind = "primary", busy = false, disabled = false }: Props) {
  const styles = useStyles(themed);
  const color = useColors();
  const primary = kind === "primary";
  return (
    <Pressable
      accessibilityRole="button"
      accessibilityState={{ busy, disabled: disabled || busy }}
      disabled={disabled || busy}
      onPress={onPress}
      style={({ pressed }) => [
        styles.button,
        primary ? styles.primary : styles.quiet,
        (pressed || disabled) && styles.dim,
      ]}
    >
      {busy ? (
        <ActivityIndicator color={primary ? color.onAccent : color.text} />
      ) : (
        <Text style={[styles.title, primary ? styles.onPrimary : styles.onQuiet]}>{title}</Text>
      )}
    </Pressable>
  );
}

const themed = (color: Colors) =>
  StyleSheet.create({
    button: {
      minHeight: 52,
      borderRadius: 14,
      paddingHorizontal: space.l,
      alignItems: "center",
      justifyContent: "center",
    },
    primary: { backgroundColor: color.accent },
    quiet: { backgroundColor: color.raised },
    dim: { opacity: 0.6 },
    title: { fontSize: 17, fontWeight: "600" },
    onPrimary: { color: color.onAccent },
    onQuiet: { color: color.text },
  });
