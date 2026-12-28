import type { Person } from "fissa-node";
import { FlatList, StyleSheet, View } from "react-native";

import { Avatar } from "@/components/Avatar";
import { Icon } from "@/components/Icon";
import { Text } from "@/components/Text";
import { personName } from "@/lib/format";
import { font, radius, space, useColors } from "@/lib/theme";

/** Someone who walked in this long ago is marked as new. */
const JUST_JOINED_MS = 3 * 60_000;

/** Members by points, the most first; with the same points, who came first. */
export function ranked(members: readonly Person[]): Person[] {
  return members
    .map((member, at) => ({ member, at }))
    .sort((one, other) => other.member.points - one.member.points || one.at - other.at)
    .map(({ member }) => member);
}

function nameOf(person: Person): string {
  return person.isMe ? "You" : personName(person.name);
}

interface StepProps {
  person: Person;
  place: 1 | 2 | 3;
}

/** One step of the podium: a face, a name, and the block they stand on. */
function Step({ person, place }: StepProps) {
  const color = useColors();
  const first = place === 1;
  const ink = first ? color.onAccent : color.text;
  return (
    <View
      accessibilityLabel={`Number ${place}: ${nameOf(person)}, ${person.points} points`}
      accessible
      style={styles.step}
    >
      {first && <Icon color={color.warning} name="award" size={24} />}
      <Avatar name={personName(person.name)} ring={person.isMe} size={first ? 72 : 56} uri={person.image} />
      <Text center numberOfLines={1} variant="strong">
        {nameOf(person)}
      </Text>
      <View
        style={[
          styles.block,
          { height: first ? 128 : place === 2 ? 88 : 64, backgroundColor: first ? color.warning : color.raised },
        ]}
      >
        <Text style={[styles.place, { color: ink }]}>{place}</Text>
        <Text style={[styles.pts, { color: ink }]}>{person.points} pts</Text>
      </View>
    </View>
  );
}

interface Props {
  members: readonly Person[];
  /** The time now, in ms since 1970. */
  now: number;
}

/** "Tonight's DJs": everyone by points, the first three on a podium. */
export function TonightsDJs({ members, now }: Props) {
  const color = useColors();
  const order = ranked(members);
  const [first, second, third] = order;
  const rest = order.slice(3);
  return (
    <FlatList
      contentContainerStyle={styles.list}
      data={rest}
      keyExtractor={(person) => person.id}
      ListHeaderComponent={
        <View style={styles.podium}>
          {second !== undefined && <Step person={second} place={2} />}
          {first !== undefined && <Step person={first} place={1} />}
          {third !== undefined && <Step person={third} place={3} />}
        </View>
      }
      renderItem={({ item: person, index }) => {
        const note = !person.here
          ? "went home"
          : now - person.joinedAtMs < JUST_JOINED_MS
            ? "just joined"
            : person.isMe && person.name !== ""
              ? personName(person.name)
              : "";
        return (
          <View
            accessibilityLabel={`Number ${index + 4}: ${nameOf(person)}, ${person.points} points`}
            accessible
            style={[styles.row, !person.here && styles.gone]}
          >
            <Text tone="faint" variant="strong" style={styles.rank}>
              {index + 4}
            </Text>
            <Avatar name={personName(person.name)} ring={person.isMe} size={36} uri={person.image} />
            <Text numberOfLines={1} variant="body" style={styles.fill}>
              {nameOf(person)}
              {note === "" ? "" : ` · ${note}`}
            </Text>
            <Text variant="item" style={[styles.numbers, { color: color.warning }]}>
              {person.points}
            </Text>
          </View>
        );
      }}
      showsVerticalScrollIndicator={false}
      style={styles.fill}
    />
  );
}

const styles = StyleSheet.create({
  fill: { flex: 1 },
  list: { paddingBottom: space.l },
  podium: {
    flexDirection: "row",
    alignItems: "flex-end",
    justifyContent: "center",
    gap: 10,
    paddingTop: space.s,
    paddingBottom: space.m,
  },
  step: { flex: 1, maxWidth: 140, alignItems: "center", gap: 6 },
  block: {
    alignSelf: "stretch",
    alignItems: "center",
    paddingTop: 12,
    gap: 2,
    borderTopLeftRadius: radius.l,
    borderTopRightRadius: radius.l,
    marginTop: 2,
  },
  place: { fontFamily: font.bold, fontSize: 22, lineHeight: 27 },
  pts: { fontFamily: font.bold, fontSize: 12, lineHeight: 15, fontVariant: ["tabular-nums"] },
  row: { flexDirection: "row", alignItems: "center", gap: 12, minHeight: 48, paddingVertical: 6 },
  rank: { width: 20, textAlign: "center", fontVariant: ["tabular-nums"] },
  numbers: { fontVariant: ["tabular-nums"] },
  gone: { opacity: 0.5 },
});
