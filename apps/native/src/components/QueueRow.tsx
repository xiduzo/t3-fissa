import type { Vote, Waiting } from "fissa-node";
import { Pressable, StyleSheet, Text, View } from "react-native";

import { type Colors, space, useStyles } from "@/lib/theme";

import { Cover } from "./Cover";

interface Props {
  waiting: Waiting;
  onVote: (vote: Vote) => void;
}

/** One queued track with its score and this member's vote. */
export function QueueRow({ waiting, onVote }: Props) {
  const styles = useStyles(themed);
  const { track, score, myVote } = waiting;
  // Pressing the vote you already cast takes it back.
  const cast = (vote: "up" | "down") => onVote(myVote === vote ? "cleared" : vote);

  return (
    <View style={styles.row}>
      <Cover uri={track.image} size={48} />
      <View style={styles.text}>
        <Text numberOfLines={1} style={styles.name}>
          {track.name}
        </Text>
        <Text numberOfLines={1} style={styles.artists}>
          {waiting.addedByMe ? "Added by you · " : ""}
          {track.artists.join(", ")}
        </Text>
      </View>
      <Pressable
        accessibilityLabel={`Vote ${track.name} down`}
        accessibilityRole="button"
        accessibilityState={{ selected: myVote === "down" }}
        hitSlop={8}
        onPress={() => cast("down")}
        style={[styles.vote, myVote === "down" && styles.voted]}
      >
        <Text style={[styles.arrow, myVote === "down" && styles.onVote]}>↓</Text>
      </Pressable>
      <Text accessibilityLabel={`Score ${score}`} style={styles.score}>
        {score}
      </Text>
      <Pressable
        accessibilityLabel={`Vote ${track.name} up`}
        accessibilityRole="button"
        accessibilityState={{ selected: myVote === "up" }}
        hitSlop={8}
        onPress={() => cast("up")}
        style={[styles.vote, myVote === "up" && styles.voted]}
      >
        <Text style={[styles.arrow, myVote === "up" && styles.onVote]}>↑</Text>
      </Pressable>
    </View>
  );
}

const themed = (color: Colors) =>
  StyleSheet.create({
    row: { flexDirection: "row", alignItems: "center", gap: space.s, paddingVertical: space.s },
    text: { flex: 1, gap: 2, marginLeft: space.xs },
    name: { color: color.text, fontSize: 16, fontWeight: "600" },
    artists: { color: color.muted, fontSize: 14 },
    vote: {
      width: 40,
      height: 40,
      borderRadius: 20,
      alignItems: "center",
      justifyContent: "center",
      backgroundColor: color.raised,
    },
    voted: { backgroundColor: color.accent },
    arrow: { color: color.text, fontSize: 18, fontWeight: "700" },
    onVote: { color: color.onAccent },
    score: {
      color: color.text,
      fontSize: 16,
      fontWeight: "700",
      minWidth: 28,
      textAlign: "center",
      fontVariant: ["tabular-nums"],
    },
  });
