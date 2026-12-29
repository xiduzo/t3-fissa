import type { Waiting } from "fissa-node";
import { StyleSheet, View } from "react-native";

import { Pill } from "@/components/Pill";

import { marksOf } from "./words";

/**
 * What happened to a waiting song besides its votes: it cut the line, was
 * boosted, is in a duel. Two labels at most. Nothing for a song without any.
 */
export function Marks({ waiting }: { waiting: Pick<Waiting, "tags" | "boost" | "shieldedUntilMs" | "linedUp"> }) {
  const marks = marksOf(waiting);
  if (marks.length === 0) {
    return null;
  }
  return (
    <View style={styles.marks}>
      {marks.map((mark) => (
        <Pill icon={mark.icon} key={mark.key} label={mark.label} tone={mark.bought ? "warning" : "outline"} />
      ))}
    </View>
  );
}

const styles = StyleSheet.create({
  marks: { flexDirection: "row", flexWrap: "wrap", gap: 4, paddingTop: 2 },
});
