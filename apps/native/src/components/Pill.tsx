import { StyleSheet, View } from "react-native";

import { type Colors, font, type, useColors } from "@/lib/theme";

import { Icon, type IconName } from "./Icon";
import { useOnLight } from "./Surface";
import { Text } from "./Text";

type PillTone = "accent" | "quiet" | "light" | "outline" | "problem" | "warning" | "ok";

function paint(color: Colors, tone: PillTone, onLight: boolean): { fill: string; ink: string; line?: string } {
  switch (tone) {
    case "accent":
      return { fill: color.accent, ink: color.onAccent };
    case "quiet":
      return onLight ? { fill: color.lineOnLight, ink: color.onLight } : { fill: color.raised, ink: color.text };
    case "light":
      return { fill: color.light, ink: color.onLight };
    case "outline":
      return { fill: "transparent", ink: color.accent, line: color.tintLine };
    case "problem":
      return { fill: color.problem, ink: color.onAccent };
    case "warning":
      return { fill: `${color.warning}26`, ink: color.warning, line: `${color.warning}60` };
    case "ok":
      return { fill: `${color.ok}1F`, ink: color.ok };
  }
}

interface PillProps {
  label: string;
  icon?: IconName;
  tone?: PillTone;
}

/** A small label that says what something is: "Happening here", "cut the line". */
export function Pill({ label, icon, tone = "quiet" }: PillProps) {
  const color = useColors();
  const { fill, ink, line } = paint(color, tone, useOnLight());
  return (
    <View style={[styles.pill, { backgroundColor: fill, borderColor: line ?? "transparent" }]}>
      {icon !== undefined && <Icon name={icon} size={12} color={ink} />}
      <Text numberOfLines={1} style={[type.captionStrong, { fontSize: 11, color: ink }]}>
        {label}
      </Text>
    </View>
  );
}

interface BadgeProps {
  /** A count or a short number: 9, "+42", 86. */
  value: string | number;
  tone?: PillTone;
  icon?: IconName;
}

/** A number in a bubble: a count on an icon, a member's points. */
export function Badge({ value, tone = "accent", icon }: BadgeProps) {
  const color = useColors();
  const { fill, ink, line } = paint(color, tone, useOnLight());
  return (
    <View style={[styles.badge, { backgroundColor: fill, borderColor: line ?? "transparent" }]}>
      {icon !== undefined && <Icon name={icon} size={11} color={ink} />}
      <Text style={{ fontFamily: font.bold, fontSize: 11, lineHeight: 14, color: ink, fontVariant: ["tabular-nums"] }}>
        {value}
      </Text>
    </View>
  );
}

const styles = StyleSheet.create({
  pill: {
    flexDirection: "row",
    alignItems: "center",
    alignSelf: "flex-start",
    gap: 4,
    borderRadius: 999,
    borderWidth: 1,
    paddingHorizontal: 8,
    paddingVertical: 3,
  },
  badge: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "center",
    alignSelf: "flex-start",
    gap: 3,
    minWidth: 20,
    height: 20,
    borderRadius: 10,
    borderWidth: 1,
    paddingHorizontal: 5,
  },
});
