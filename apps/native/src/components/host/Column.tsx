import type { ReactNode } from "react";
import { StyleSheet, View } from "react-native";

import { COLUMN, space } from "@/lib/theme";

/** The content of a screen with 24 between its parts. `Screen` keeps it to the column's width. */
export function Column({ children, fill = false }: { children: ReactNode; fill?: boolean }) {
  return <View style={[styles.column, fill && styles.fill]}>{children}</View>;
}

const styles = StyleSheet.create({
  column: { width: "100%", maxWidth: COLUMN, alignSelf: "center", gap: space.l },
  fill: { flex: 1 },
});
