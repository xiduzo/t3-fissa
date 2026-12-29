import type { Vote, Waiting } from "fissa-node";
import { Pressable, StyleSheet, View } from "react-native";

import { radius, useColors } from "@/lib/theme";

import { Cover } from "./Cover";
import { explicitSaid, SongName } from "./Explicit";
import { IconButton } from "./IconButton";
import { Marks } from "./points/Marks";
import { marksOf } from "./points/words";
import { Text } from "./Text";

interface Props {
  waiting: Waiting;
  onVote: (vote: Vote) => void;
  /** Who added it, after the artists: "Juno Halve · Noor". */
  addedByName?: string;
  /** Highlights the row as the member's own. Default: `waiting.addedByMe`. */
  mine?: boolean;
  /** Replaces the second line, in the accent colour: "yours · in about 5 min". */
  hint?: string;
  /** A tap on the row, outside the arrows. */
  onPress?: () => void;
  /** Holding the row: the actions on a track. */
  onLongPress?: () => void;
}

function signed(score: number): string {
  // A real minus sign: as wide as the plus.
  return score > 0 ? `+${score}` : score < 0 ? `−${-score}` : "0";
}

/** One queued track with its score and this member's vote. */
export function QueueRow({ waiting, onVote, addedByName, mine, hint, onPress, onLongPress }: Props) {
  const color = useColors();
  const { track, score, myVote } = waiting;
  const own = mine ?? waiting.addedByMe;
  // Pressing the vote you already cast takes it back.
  const cast = (vote: "up" | "down") => onVote(myVote === vote ? "cleared" : vote);
  const second =
    hint ?? [track.artists.join(", "), own ? "yours" : (addedByName ?? "")].filter((text) => text !== "").join(" · ");
  const marks = marksOf(waiting)
    .map((mark) => mark.label)
    .join(", ");

  return (
    <Pressable
      accessibilityHint={onLongPress === undefined ? undefined : "Hold for more"}
      accessibilityLabel={`${track.name}${explicitSaid(track)}, ${second}, score ${score}${marks === "" ? "" : `, ${marks}`}`}
      disabled={onPress === undefined && onLongPress === undefined}
      onLongPress={onLongPress}
      onPress={onPress}
      style={[styles.row, own && { backgroundColor: color.tint, borderColor: color.tintLine }]}
    >
      <Cover uri={track.image} size={48} />
      <View style={styles.text}>
        <SongName track={track} />
        <Text
          numberOfLines={1}
          tone={hint === undefined ? "muted" : "accent"}
          variant={hint === undefined ? "caption" : "captionStrong"}
        >
          {second}
        </Text>
        <Marks waiting={waiting} />
      </View>
      <View style={styles.votes}>
        <IconButton
          icon="arrow-up"
          kind={myVote === "up" ? "filled" : "plain"}
          label={`Vote ${track.name} up`}
          onPress={() => cast("up")}
          selected={myVote === "up"}
          size={32}
        />
        <Text accessibilityLabel={`Score ${score}`} variant="strong" style={styles.score}>
          {signed(score)}
        </Text>
        <IconButton
          icon="arrow-down"
          kind={myVote === "down" ? "filled" : "plain"}
          label={`Vote ${track.name} down`}
          onPress={() => cast("down")}
          selected={myVote === "down"}
          size={32}
        />
      </View>
    </Pressable>
  );
}

const styles = StyleSheet.create({
  row: {
    flexDirection: "row",
    alignItems: "center",
    gap: 12,
    minHeight: 64,
    paddingVertical: 8,
    paddingHorizontal: 10,
    borderRadius: radius.l,
    borderWidth: 1,
    borderColor: "transparent",
  },
  text: { flex: 1, gap: 2 },
  votes: { flexDirection: "row", alignItems: "center", gap: 2 },
  score: { minWidth: 22, textAlign: "center", fontVariant: ["tabular-nums"] },
});
