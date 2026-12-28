import { ActivityIndicator } from "react-native";

import { Screen } from "@/components/Screen";
import { Text } from "@/components/Text";
import { space, useColors } from "@/lib/theme";

import { Column } from "./Column";

/** A whole screen that waits for the node: there is nothing to show the shape of yet. */
export function Busy({ label }: { label: string }) {
  const color = useColors();
  return (
    <Screen>
      <Column fill center gap={space.m}>
        <ActivityIndicator accessibilityLabel={label} color={color.accent} />
        <Text center tone="muted">
          {label}
        </Text>
      </Column>
    </Screen>
  );
}
