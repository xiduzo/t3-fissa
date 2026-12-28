import type { View as PartyView } from "fissa-node";
import { Pressable, StyleSheet, View } from "react-native";

import { AvatarStack } from "@/components/Avatar";
import { PointsPill } from "@/components/points/PointsPill";
import { Text } from "@/components/Text";
import { partyName, personName } from "@/lib/format";
import { useColors } from "@/lib/theme";

interface Props {
  party: PartyView;
  /** A tap on the faces: who is here. */
  onPeople: () => void;
  /** A tap on the member's points: what they buy. With it the points show. */
  onPoints?: () => void;
}

/** The room's name, who hosts it, the member's points and who is here. */
export function PartyHeader({ party, onPeople, onPoints }: Props) {
  const color = useColors();
  const here = party.members.filter((member) => member.here);
  const count = here.length === 1 ? "1 person here" : `${here.length} people here`;
  return (
    <View style={styles.header}>
      <View style={styles.text}>
        <Text accessibilityRole="header" numberOfLines={1} variant="title">
          {partyName(party)}
        </Text>
        <View style={styles.host}>
          <View style={[styles.dot, { backgroundColor: color.accent }]} />
          <Text numberOfLines={1} tone="muted" variant="small" style={styles.fill}>
            {party.isHost ? "Hosted by you" : `Hosted by ${personName(party.host?.name ?? "")}`}
          </Text>
        </View>
      </View>
      {onPoints !== undefined && <PointsPill onPress={onPoints} points={party.points} />}
      {here.length > 0 && (
        <Pressable
          accessibilityHint="Shows who is here"
          accessibilityLabel={count}
          accessibilityRole="button"
          hitSlop={8}
          onPress={onPeople}
          style={({ pressed }) => pressed && styles.pressed}
        >
          <AvatarStack
            people={here.map((member) => ({ uri: member.image, name: personName(member.name) }))}
            // The points take the room of one face.
            max={onPoints === undefined ? 3 : 2}
            total={here.length}
          />
        </Pressable>
      )}
    </View>
  );
}

const styles = StyleSheet.create({
  header: { flexDirection: "row", alignItems: "center", gap: 10 },
  text: { flex: 1, gap: 2 },
  host: { flexDirection: "row", alignItems: "center", gap: 6 },
  dot: { width: 8, height: 8, borderRadius: 4 },
  fill: { flex: 1 },
  pressed: { opacity: 0.7 },
});
