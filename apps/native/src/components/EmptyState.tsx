import { StyleSheet, View } from "react-native";

import { useColors } from "@/lib/theme";

import { Button } from "./Button";
import { Card } from "./Card";
import { Icon, type IconName } from "./Icon";
import { Text } from "./Text";

interface Action {
  title: string;
  onPress: () => void;
  icon?: IconName;
}

interface Props {
  icon: IconName;
  title: string;
  body?: string;
  /** The one way forward, as a filled button. */
  action?: Action;
  /** A second way, as a text button under it. */
  secondary?: Action;
  /** `problem` colours the icon as something that went wrong. */
  tone?: "accent" | "problem";
  /** Draws a dashed card around it, for an empty place in a list. Default false: centred in the space it gets. */
  boxed?: boolean;
}

/** What a screen shows when there is nothing yet, or when something went wrong. */
export function EmptyState({ icon, title, body, action, secondary, tone = "accent", boxed = false }: Props) {
  const color = useColors();
  const ink = tone === "problem" ? color.problem : color.accent;
  const content = (
    <>
      <View style={[styles.circle, { backgroundColor: tone === "problem" ? color.problemTint : color.tint }]}>
        <Icon name={icon} size={26} color={ink} />
      </View>
      <View style={styles.text}>
        <Text center variant="subhead">
          {title}
        </Text>
        {body !== undefined && (
          <Text center variant="small" tone="muted">
            {body}
          </Text>
        )}
      </View>
      {action !== undefined && (
        <Button icon={action.icon} tone={tone} title={action.title} onPress={action.onPress} />
      )}
      {secondary !== undefined && (
        <Button icon={secondary.icon} kind="ghost" title={secondary.title} onPress={secondary.onPress} />
      )}
    </>
  );
  if (boxed) {
    return (
      <Card kind="dashed" padding={24} gap={14} style={styles.boxed}>
        {content}
      </Card>
    );
  }
  return <View style={styles.free}>{content}</View>;
}

const styles = StyleSheet.create({
  circle: { width: 64, height: 64, borderRadius: 32, alignItems: "center", justifyContent: "center" },
  text: { gap: 8, alignSelf: "stretch" },
  boxed: { alignItems: "center", borderRadius: 24 },
  free: { flex: 1, alignItems: "center", justifyContent: "center", gap: 16, paddingHorizontal: 8 },
});
