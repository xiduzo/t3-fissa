import type { Nearby } from "fissa-node";
import { StyleSheet, View } from "react-native";

import { Button } from "@/components/Button";
import { Card } from "@/components/Card";
import { Cover } from "@/components/Cover";
import { SongName } from "@/components/Explicit";
import { Pill } from "@/components/Pill";
import { SpotifyLink } from "@/components/SpotifyLink";
import { Text } from "@/components/Text";

import { nearbyName, otherVersion, peopleHere } from "./words";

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
          <Cover uri={playing.image} size={36} />
          <View style={styles.song}>
            <Text variant="overline" tone="accent">
              Now playing
            </Text>
            <SongName
              track={{
                name:
                  playing.artists.length === 0 ? playing.name : `${playing.name} · ${playing.artists.join(", ")}`,
                explicit: playing.explicit,
              }}
              variant="strong"
            />
          </View>
        </View>
      )}
      {/* A beacon names the song and not its id, so the link looks the song up in Spotify. */}
      {playing !== null && <SpotifyLink search={[playing.name, ...playing.artists].join(" ")} />}
      {fissa.protocol === "same" ? (
        <Button icon="arrow-right" title="Join" onPress={onJoin} />
      ) : (
        <Text variant="small" tone="muted">
          {otherVersion[fissa.protocol].title}
        </Text>
      )}
    </Card>
  );
}

const styles = StyleSheet.create({
  head: { gap: 6 },
  playing: { flexDirection: "row", alignItems: "center", gap: 12 },
  song: { flex: 1, gap: 2 },
});
