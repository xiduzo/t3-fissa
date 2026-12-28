import type { Person } from "fissa-node";
import { Pressable, StyleSheet, View } from "react-native";

import { Avatar } from "@/components/Avatar";
import { Text } from "@/components/Text";
import { personName } from "@/lib/format";

import { count } from "./words";

/** For how long after walking in someone has "just joined". */
const JUST_MS = 5 * 60_000;

interface Props {
  person: Person;
  now: number;
  /** How many tiles share a line. */
  columns: number;
  /** Set for the host, on anyone but themselves: opens what the host can do with them. */
  onPress?: () => void;
}

/** What to say under a name. */
function note(person: Person, now: number): string | null {
  if (person.isMe) return person.isHost ? "you · host" : "you";
  if (person.isHost) return "host";
  if (!person.here) return "went home";
  return now - person.joinedAtMs < JUST_MS ? "just joined" : null;
}

/** One face in the grid of who is here. */
export function PersonTile({ person, now, columns, onPress }: Props) {
  const name = personName(person.name);
  const under = note(person, now);
  const tile = (
    <View style={[styles.tile, !person.here && styles.gone]}>
      <Avatar name={name} ring={person.isMe} size={64} uri={person.image} />
      <Text center numberOfLines={1} variant="item">
        {name}
      </Text>
      {under !== null && (
        <Text center numberOfLines={1} tone="muted" variant="caption">
          {under}
        </Text>
      )}
    </View>
  );
  // Rounded down, so the last tile of a line never wraps on a rounding error.
  const width = { width: `${Math.floor(10_000 / columns) / 100}%` } as const;
  if (onPress === undefined) {
    return (
      <View accessible accessibilityLabel={under === null ? name : `${name}, ${under}`} style={width}>
        {tile}
      </View>
    );
  }
  return (
    <Pressable
      accessibilityHint="Opens what you can do as the host"
      accessibilityLabel={`${name}, ${count(person.tracks, "song")} in the queue`}
      accessibilityRole="button"
      onPress={onPress}
      style={({ pressed }) => [width, pressed && styles.pressed]}
    >
      {tile}
    </Pressable>
  );
}

const styles = StyleSheet.create({
  tile: { alignItems: "center", gap: 6, paddingVertical: 12, paddingHorizontal: 4, minHeight: 112 },
  gone: { opacity: 0.45 },
  pressed: { opacity: 0.7 },
});
