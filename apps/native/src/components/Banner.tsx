import type { ReactNode } from "react";
import { StyleSheet, View } from "react-native";

import { radius, useColors } from "@/lib/theme";

import { Button } from "./Button";
import { Icon, type IconName } from "./Icon";
import { OnLight } from "./Surface";
import { Text } from "./Text";

interface Props {
  title: string;
  body?: string;
  /**
   * `light`: news for everyone, on the theme's light colour ("Noor, Ayo and
   * Lise walked in"). `strip`: one line of news in a light pill ("Song duel
   * after the next song"). `problem`: something is off and the member can fix
   * it ("Wi-Fi and Bluetooth are off"). `pending`: the app is working on it
   * ("Reconnecting…").
   */
  kind?: "light" | "strip" | "problem" | "pending";
  icon?: IconName;
  /** A small button on the right (`problem`, `pending`) or under the text (`light`). */
  action?: { title: string; onPress: () => void };
  /** Shown above the title of a `light` banner: faces, a cover. */
  children?: ReactNode;
  /** A short note at the right end of a `strip`: "get ready". */
  note?: string;
}

export function Banner({ title, body, kind = "light", icon, action, children, note }: Props) {
  const color = useColors();

  if (kind === "light") {
    return (
      <OnLight>
        <View accessibilityRole="summary" style={[styles.light, { backgroundColor: color.light }]}>
          {children}
          {icon !== undefined && <Icon name={icon} size={22} />}
          <Text variant="subhead">{title}</Text>
          {body !== undefined && (
            <Text variant="strong" tone="muted" style={styles.regular}>
              {body}
            </Text>
          )}
          {action !== undefined && <Button kind="primary" size="small" title={action.title} onPress={action.onPress} />}
        </View>
      </OnLight>
    );
  }

  if (kind === "strip") {
    return (
      <OnLight>
        <View accessibilityRole="summary" style={[styles.strip, { backgroundColor: color.light }]}>
          {icon !== undefined && <Icon name={icon} size={14} />}
          <Text numberOfLines={1} variant="captionStrong" style={styles.fill}>
            {title}
          </Text>
          {note !== undefined && (
            <Text variant="caption" tone="muted">
              {note}
            </Text>
          )}
        </View>
      </OnLight>
    );
  }

  const problem = kind === "problem";
  const ink = problem ? color.problem : color.warning;
  return (
    <View
      accessibilityRole="alert"
      style={[
        styles.alert,
        problem
          ? { backgroundColor: color.problemTint, borderColor: color.problemLine }
          : { backgroundColor: `${color.warning}1A`, borderColor: `${color.warning}60` },
      ]}
    >
      {icon !== undefined && <Icon name={icon} size={20} color={ink} />}
      <View style={styles.text}>
        <Text variant="strong">{title}</Text>
        {body !== undefined && (
          <Text variant="caption" tone="muted">
            {body}
          </Text>
        )}
      </View>
      {action !== undefined && (
        <Button
          kind="primary"
          size="small"
          tone={problem ? "problem" : "accent"}
          title={action.title}
          onPress={action.onPress}
        />
      )}
    </View>
  );
}

const styles = StyleSheet.create({
  light: { borderRadius: radius.xl, padding: 20, gap: 10 },
  regular: { fontFamily: "Inter_400Regular" },
  strip: {
    flexDirection: "row",
    alignItems: "center",
    gap: 8,
    borderRadius: radius.pill,
    paddingHorizontal: 14,
    paddingVertical: 10,
  },
  fill: { flex: 1 },
  alert: {
    flexDirection: "row",
    alignItems: "center",
    gap: 12,
    borderRadius: radius.l,
    borderWidth: 1,
    padding: 14,
  },
  text: { flex: 1, gap: 2 },
});
