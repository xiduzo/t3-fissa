import type { Recap } from "fissa-node";
import { Pressable, StyleSheet, View } from "react-native";

import { Cover } from "@/components/Cover";
import { explicitSaid, SongName } from "@/components/Explicit";
import { Badge } from "@/components/Pill";
import { openInSpotify, SpotifyLink } from "@/components/SpotifyLink";
import { Text } from "@/components/Text";
import { personName } from "@/lib/format";
import { font } from "@/lib/theme";

import { signed } from "./words";

interface Props {
  /** The night's best songs, best first. */
  top: Recap["top"];
}

/**
 * "Won the room": the songs of the night with the highest score. Spotify's
 * logo and link stand above the list, and a tap on a song shows it in
 * Spotify.
 */
export function WonTheRoom({ top }: Props) {
  if (top.length === 0) {
    return null;
  }
  return (
    <View style={styles.list}>
      <View style={styles.head}>
        <Text accessibilityRole="header" variant="heading" style={styles.regular}>
          Won the room
        </Text>
        <SpotifyLink />
      </View>
      {top.map(({ track, score, addedByName }) => (
        <Pressable
          accessibilityHint="Shows it in Spotify"
          accessibilityLabel={`${track.name}${explicitSaid(track)} by ${track.artists.join(", ")}, ${signed(score)} votes, added by ${personName(addedByName)}`}
          accessibilityRole="link"
          key={track.id}
          onPress={() => void openInSpotify({ track: track.id })}
          style={({ pressed }) => [styles.song, pressed && styles.pressed]}
        >
          <Cover size={80} uri={track.image} />
          <View style={styles.text}>
            <SongName track={track} variant="subhead" />
            <Text numberOfLines={1} tone="muted" variant="small">
              {track.artists.join(", ")}
            </Text>
            <View style={styles.by}>
              <Badge value={signed(score)} />
              <Text numberOfLines={1} tone="muted" variant="small" style={styles.fill}>
                by {personName(addedByName)}
              </Text>
            </View>
          </View>
        </Pressable>
      ))}
    </View>
  );
}

const styles = StyleSheet.create({
  list: { gap: 14 },
  head: { gap: 12 },
  song: { flexDirection: "row", alignItems: "center", gap: 16 },
  text: { flex: 1, gap: 6 },
  by: { flexDirection: "row", alignItems: "center", gap: 8 },
  fill: { flex: 1 },
  regular: { fontFamily: font.regular },
  pressed: { opacity: 0.7 },
});
