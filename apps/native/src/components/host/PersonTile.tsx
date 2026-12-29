import { MenuView } from "@expo/ui/community/menu";
import type { Person } from "fissa-node";
import { StyleSheet, useWindowDimensions, View } from "react-native";

import { Avatar } from "@/components/Avatar";
import { Text } from "@/components/Text";
import { personName } from "@/lib/format";
import { COLUMN, space } from "@/lib/theme";

import { askHandOver, askRemove } from "./asks";
import { count } from "./words";

/** For how long after walking in someone has "just joined". */
const JUST_MS = 5 * 60_000;

interface Props {
  person: Person;
  now: number;
  /** How many tiles share a line. */
  columns: number;
  /** For the host, on anyone but themselves: a tap opens what the host can do with them. */
  hosted?: boolean;
}

/** What to say under a name. */
function note(person: Person, now: number): string | null {
  if (person.isMe) return person.isHost ? "you · host" : "you";
  if (person.isHost) return "host";
  if (!person.here) return "went home";
  return now - person.joinedAtMs < JUST_MS ? "just joined" : null;
}

/** One face in the grid of who is here. */
export function PersonTile({ person, now, columns, hosted = false }: Props) {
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
  // In points, not a share: the menu sizes itself to what is in it. Rounded
  // down, so the last tile of a line never wraps on a rounding error.
  const window = useWindowDimensions().width;
  const width = { width: Math.floor(Math.min(window - 2 * space.l, COLUMN) / columns) };
  if (!hosted) {
    return (
      <View accessible accessibilityLabel={under === null ? name : `${name}, ${under}`} style={width}>
        {tile}
      </View>
    );
  }
  return (
    <MenuView
      actions={[
        { id: "host", title: `Make ${name} host`, image: "rosette", attributes: { hidden: !person.here } },
        { id: "remove", title: `Remove ${name}`, image: "person.badge.minus", attributes: { destructive: true } },
      ]}
      colorScheme="dark"
      onPressAction={({ nativeEvent }) =>
        void (nativeEvent.event === "host" ? askHandOver(person) : askRemove(person))
      }
      title={`${count(person.tracks, "song")} in the queue`}
    >
      <View
        accessibilityHint="Opens what you can do as the host"
        accessibilityLabel={`${name}, ${count(person.tracks, "song")} in the queue`}
        accessibilityRole="button"
        accessible
        style={width}
      >
        {tile}
      </View>
    </MenuView>
  );
}

const styles = StyleSheet.create({
  tile: { alignItems: "center", gap: 6, paddingVertical: 12, paddingHorizontal: 4, minHeight: 112 },
  gone: { opacity: 0.45 },
});
