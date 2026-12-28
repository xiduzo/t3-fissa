import type { Nearby } from "fissa-node";
import { StyleSheet, View } from "react-native";

import { Button } from "@/components/Button";
import { Card } from "@/components/Card";
import { Cover } from "@/components/Cover";
import { Pill } from "@/components/Pill";
import { Text } from "@/components/Text";

import { nearbyName, peopleHere } from "./words";

interface Props {
  fissa: Nearby;
  onJoin: () => void;
}

/** A fissa that is going on in the room the member is in. */
export function NearbyCard({ fissa, onJoin }: Props) {
  const playing = fissa.nowPlaying;
  return (
    <Card kind="tint" padding={20} gap={16}>
      <View style={styles.head}>
        <Pill tone="accent" icon="radio" label="Happening here" />
        <Text accessibilityRole="header" numberOfLines={2} variant="title">
          {nearbyName(fissa)}
        </Text>
        <Text variant="small" tone="muted">
          {peopleHere(fissa.people)}
        </Text>
      </View>
      {playing !== null && (
        <View style={styles.playing}>
          <Cover uri={playing.image} size={36} radius={18} />
          <View style={styles.song}>
            <Text variant="overline" tone="accent">
              Now playing
            </Text>
            <Text numberOfLines={1} variant="strong">
              {playing.artists.length === 0
                ? playing.name
                : `${playing.name} · ${playing.artists.join(", ")}`}
            </Text>
          </View>
        </View>
      )}
      <Button icon="arrow-right" title="Join" onPress={onJoin} />
    </Card>
  );
}

const styles = StyleSheet.create({
  head: { gap: 6 },
  playing: { flexDirection: "row", alignItems: "center", gap: 12 },
  song: { flex: 1, gap: 2 },
});
