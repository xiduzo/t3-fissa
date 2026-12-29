import type { Waiting } from "fissa-node";
import { Pressable, StyleSheet, View } from "react-native";

import { Cover } from "@/components/Cover";
import { explicitSaid, SongName } from "@/components/Explicit";
import { Text } from "@/components/Text";

import { artistsOf, votes } from "./words";

interface Props {
  waiting: Waiting;
  /** Its place in the queue, from 1. */
  place: number;
  /** When it plays, said loosely: "up next", "in about 5 min". Null when that is too far off to say. */
  when: string | null;
  /** Opens the song's sheet. */
  onPress: () => void;
}

/** One of the member's own songs in "Your songs", with when it plays. */
export function YourSong({ waiting, place, when, onPress }: Props) {
  // A song far back with no votes is the first the room lets go.
  const needsVotes = waiting.score <= 0 && place > 5;
  const second = `${artistsOf(waiting.track)} · #${place}${needsVotes ? " · needs votes" : ""}`;
  return (
    <Pressable
      accessibilityHint="Shows what you can do with it"
      accessibilityLabel={`${waiting.track.name}${explicitSaid(waiting.track)}, ${second}, ${when ?? "not yet"}, ${votes(waiting.score)}`}
      accessibilityRole="button"
      onPress={onPress}
      style={({ pressed }) => [styles.row, pressed && styles.pressed]}
    >
      <Cover size={56} uri={waiting.track.image} />
      <View style={styles.text}>
        <SongName lines={2} track={waiting.track} />
        <Text numberOfLines={1} tone="muted" variant="caption">
          {second}
        </Text>
      </View>
      <View style={styles.when}>
        <Text tone={when === null ? "muted" : "accent"} variant="captionStrong">
          {when ?? "not yet"}
        </Text>
        <Text tone="muted" variant="caption">
          {votes(waiting.score)}
        </Text>
      </View>
    </Pressable>
  );
}

const styles = StyleSheet.create({
  row: { flexDirection: "row", alignItems: "center", gap: 12, minHeight: 72, paddingVertical: 8 },
  text: { flex: 1, gap: 4 },
  when: { alignItems: "flex-end", gap: 4 },
  pressed: { opacity: 0.7 },
});
