import { ActivityIndicator, StyleSheet, View } from "react-native";

import { Icon } from "@/components/Icon";
import { Text } from "@/components/Text";
import { useColors } from "@/lib/theme";

export interface Step {
  label: string;
  state: "done" | "now" | "next";
}

const said = { done: "done", now: "in progress", next: "not yet" } as const;

/** What the app is doing while a member waits, one line per step. */
export function Steps({ steps }: { steps: readonly Step[] }) {
  const color = useColors();
  return (
    <View style={styles.steps}>
      {steps.map((step) => (
        <View
          accessible
          accessibilityLabel={`${step.label}, ${said[step.state]}`}
          key={step.label}
          style={styles.step}
        >
          {step.state === "done" ? (
            <View style={[styles.mark, { backgroundColor: color.accent }]}>
              <Icon name="check" size={14} color={color.onAccent} />
            </View>
          ) : step.state === "now" ? (
            <View style={styles.mark}>
              <ActivityIndicator color={color.accent} />
            </View>
          ) : (
            <View
              style={[
                styles.mark,
                styles.ring,
                { borderColor: color.tintLine },
              ]}
            />
          )}
          <Text
            tone={
              step.state === "next"
                ? "faint"
                : step.state === "now"
                  ? "text"
                  : "muted"
            }
            variant={step.state === "now" ? "item" : "body"}
          >
            {step.label}
          </Text>
        </View>
      ))}
    </View>
  );
}

const styles = StyleSheet.create({
  steps: { gap: 10 },
  step: { flexDirection: "row", alignItems: "center", gap: 10 },
  mark: {
    width: 26,
    height: 26,
    borderRadius: 13,
    alignItems: "center",
    justifyContent: "center",
  },
  ring: { borderWidth: 2 },
});
