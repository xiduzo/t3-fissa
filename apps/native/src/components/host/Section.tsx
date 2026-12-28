import type { ReactNode } from "react";
import { StyleSheet, View } from "react-native";

import { Card } from "@/components/Card";
import { Text } from "@/components/Text";

interface Props {
  /** The label above the card, shown in capitals: "The room". */
  label: string;
  /** `Row`s. Give the last one `divider={false}`. */
  children: ReactNode;
  /** A line under the card. */
  note?: string;
}

/** A labelled card of settings rows. */
export function Section({ label, children, note }: Props) {
  return (
    <View style={styles.section}>
      <Text accessibilityRole="header" tone="faint" variant="overline">
        {label}
      </Text>
      <Card gap={0} style={styles.card}>
        {children}
      </Card>
      {note !== undefined && (
        <Text tone="faint" variant="caption">
          {note}
        </Text>
      )}
    </View>
  );
}

const styles = StyleSheet.create({
  section: { gap: 8 },
  card: { paddingVertical: 4 },
});
