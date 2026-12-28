import type { View as Party } from "fissa-node";
import { StyleSheet, View } from "react-native";

import { Avatar } from "@/components/Avatar";
import { Button } from "@/components/Button";
import { Card } from "@/components/Card";
import { Icon } from "@/components/Icon";
import { Text } from "@/components/Text";
import { personName, timeOfDay } from "@/lib/format";
import { font, useColors } from "@/lib/theme";

interface Props {
  party: Party;
  /** Whether someone else is here to hand over to. */
  canHandOver: boolean;
  onHandOver: () => void;
}

/** Who the host is, and what only they can do. */
export function HostCard({ party, canHandOver, onHandOver }: Props) {
  const color = useColors();
  const host = party.host;
  if (host === null) return null;
  const name = personName(host.name);

  if (!host.here) {
    return (
      <Card kind="outline" padding={20} style={styles.card}>
        <Icon color={color.warning} name="moon" size={24} />
        <Text center variant="subhead">
          {name} went home
        </Text>
        <Text center tone="muted" variant="small">
          They are still the host. Until they are back, nobody can skip or remove songs, change the rules or wrap up
          the night.
        </Text>
      </Card>
    );
  }

  return (
    <Card kind="gradient" padding={24} gap={14} style={styles.card}>
      <View style={[styles.face, { borderColor: color.onLight }]}>
        <Avatar name={name} size={92} uri={host.image} />
      </View>
      <Text accessibilityRole="header" center variant="headline">
        {party.isHost ? "You're the host" : `${name} is the host`}
      </Text>
      <Text center tone="muted" variant="strong" style={styles.regular}>
        {party.isHost
          ? "Only you can skip or remove songs, change the rules and wrap up the night."
          : `Only ${name} can skip or remove songs, change the rules and wrap up the night.`}
      </Text>
      {party.handedOver !== null && (
        <Text center tone="muted" variant="caption">
          Made host by {personName(party.handedOver.byName)} at {timeOfDay(party.handedOver.atMs)}
        </Text>
      )}
      {party.isHost &&
        (canHandOver ? (
          // The wrapper takes the width of the button, so the card can centre it.
          <View>
            <Button icon="award" size="small" title="Make someone else host" onPress={onHandOver} />
          </View>
        ) : (
          <Text center tone="muted" variant="caption">
            Nobody else is here yet to hand over to.
          </Text>
        ))}
    </Card>
  );
}

const styles = StyleSheet.create({
  card: { alignItems: "center", borderRadius: 24 },
  face: { borderWidth: 3, borderRadius: 999 },
  regular: { fontFamily: font.regular },
});
