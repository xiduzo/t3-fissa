import type { ReactNode } from "react";
import { StyleSheet, View } from "react-native";

import { COLUMN, space } from "@/lib/theme";

interface Props {
  children: ReactNode;
  /** Space between children. Default 24. */
  gap?: number;
  /** Takes the height that is left. */
  fill?: boolean;
  /** Puts the children in the middle of that height. */
  center?: boolean;
}

/**
 * The screens before a party are forms and short lists: on a tablet or a Mac
 * they stay a column a thumb could cross, in the middle of the screen.
 */
export function Column({
  children,
  gap = space.l,
  fill = false,
  center = false,
}: Props) {
  return (
    <View
      style={[
        styles.column,
        { gap },
        fill && styles.fill,
        center && styles.center,
      ]}
    >
      {children}
    </View>
  );
}

const styles = StyleSheet.create({
  column: { width: "100%", maxWidth: COLUMN, alignSelf: "center" },
  fill: { flex: 1 },
  center: { justifyContent: "center", alignItems: "center" },
});
