import type { Playlist } from "fissa-node";
import type { ReactNode } from "react";
import { Pressable, ScrollView, StyleSheet, View } from "react-native";

import { Cover } from "@/components/Cover";
import { Icon } from "@/components/Icon";
import { Skeleton } from "@/components/Skeleton";
import { SpotifyLink } from "@/components/SpotifyLink";
import { Text } from "@/components/Text";
import { radius, space, useColors } from "@/lib/theme";

/** The choice "any of my playlists". */
export const SURPRISE = "surprise";

const SIZE = 106;

interface Props {
  /** Null while they load. */
  playlists: readonly Playlist[] | null;
  /** A playlist's id, `SURPRISE`, or null for a fissa that starts empty. */
  chosen: string | null;
  /** Choosing the chosen one again takes the choice away. */
  onChoose: (choice: string | null) => void;
}

/**
 * The member's playlists as squares, to start a fissa from. Spotify's logo
 * and the link to Spotify stand above them: the covers and names are its.
 */
export function PlaylistPicker({ playlists, chosen, onChoose }: Props) {
  const color = useColors();

  const tile = (id: string, name: string, hint: string, square: ReactNode) => {
    const selected = chosen === id;
    return (
      <Pressable
        accessibilityHint={hint}
        accessibilityLabel={name}
        accessibilityRole="radio"
        accessibilityState={{ selected }}
        key={id}
        onPress={() => onChoose(selected ? null : id)}
        style={({ pressed }) => [styles.tile, pressed && styles.pressed]}
      >
        <View
          style={[
            styles.ring,
            { borderColor: selected ? color.light : "transparent" },
          ]}
        >
          {square}
        </View>
        <Text
          numberOfLines={1}
          variant="strong"
          tone={selected ? "text" : "muted"}
        >
          {name}
        </Text>
      </Pressable>
    );
  };

  return (
    <View style={styles.all}>
      {playlists !== null && playlists.length > 0 && <SpotifyLink />}
      <ScrollView
        accessibilityRole="radiogroup"
        contentContainerStyle={styles.row}
        horizontal
        showsHorizontalScrollIndicator={false}
        style={styles.bleed}
      >
        {playlists === null
          ? [0, 1, 2].map((at) => (
              <View key={at} style={styles.tile}>
                <View style={styles.ring}>
                  <Skeleton width={SIZE} height={SIZE} radius={4} />
                </View>
                <Skeleton width={72} height={12} />
              </View>
            ))
          : playlists.map((playlist) =>
              tile(
                playlist.id,
                playlist.name,
                playlist.tracks === 1 ? "1 song" : `${playlist.tracks} songs`,
                <Cover uri={playlist.image} size={SIZE} />,
              ),
            )}
        {playlists !== null &&
          playlists.length > 1 &&
          tile(
            SURPRISE,
            "Surprise me",
            "Starts from one of your playlists, picked for you",
            <View style={[styles.surprise, { backgroundColor: color.raised }]}>
              <Icon name="shuffle" size={28} color={color.accent} />
            </View>,
          )}
      </ScrollView>
    </View>
  );
}

const styles = StyleSheet.create({
  all: { gap: 12 },
  // The row runs to the edges of the screen, past the screen's side padding.
  bleed: { marginHorizontal: -space.l, flexGrow: 0 },
  row: { paddingHorizontal: space.l - 3, gap: 6 },
  tile: { width: SIZE + 6, gap: 6 },
  ring: {
    borderWidth: 3,
    // A cover has corners of 4 (Spotify's rule), and the ring sits 3 outside it.
    borderRadius: 7,
    alignSelf: "flex-start",
    borderColor: "transparent",
  },
  surprise: {
    width: SIZE,
    height: SIZE,
    borderRadius: radius.l,
    alignItems: "center",
    justifyContent: "center",
  },
  pressed: { opacity: 0.75 },
});
