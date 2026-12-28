import type { ReactNode } from "react";
import { StyleSheet, View } from "react-native";

import { space } from "@/lib/theme";

/** How wide a column of settings or text stays readable. */
const READABLE = 560;

/** The content of a screen, kept to a readable width and centred on a wide one. */
export function Column({ children, fill = false }: { children: ReactNode; fill?: boolean }) {
  return <View style={[styles.column, fill && styles.fill]}>{children}</View>;
}

const styles = StyleSheet.create({
  column: { width: "100%", maxWidth: READABLE, alignSelf: "center", gap: space.l },
  fill: { flex: 1 },
});
