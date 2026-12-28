import { Image, StyleSheet, View } from "react-native";

import { type Colors, useStyles } from "@/lib/theme";

/** A track's cover art, or an empty tile when it has none. */
export function Cover({ uri, size }: { uri: string | null; size: number }) {
  const styles = useStyles(themed);
  const shape = { width: size, height: size, borderRadius: size / 8 };
  if (uri === null) {
    return <View style={[styles.empty, shape]} />;
  }
  return <Image accessibilityIgnoresInvertColors source={{ uri }} style={shape} />;
}

const themed = (color: Colors) =>
  StyleSheet.create({
    empty: { backgroundColor: color.raised },
  });
