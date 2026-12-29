import type { Track } from "fissa-node";
import type { ReactNode } from "react";
import { Pressable, StyleSheet, View } from "react-native";

import { Cover } from "@/components/Cover";
import { explicitSaid, SongName } from "@/components/Explicit";
import { Skeleton } from "@/components/Skeleton";
import { Text } from "@/components/Text";
import { radius } from "@/lib/theme";

interface Props {
  /** A song, or a playlist: that has no `explicit`. */
  track: Pick<Track, "name" | "image"> & { explicit?: boolean };
  /** The line under the name: "The Night Buses · already queued at #2". */
  second: string;
  /** Width of the cover. Default 48. */
  cover?: number;
  /** Greyed out: the room's rules refuse this song. */
  dim?: boolean;
  /** A tap on the cover or the words: a closer look, with the way to Spotify. */
  onPress?: () => void;
  /** What the member can do with it, at the right end. */
  children?: ReactNode;
}

/** A song that is not in the queue view: a search result, a suggestion, a pick. */
export function SongRow({ track, second, cover = 48, dim = false, onPress, children }: Props) {
  const song = (
    <>
      <Cover size={cover} uri={track.image} />
      <View style={styles.text}>
        <SongName track={track} />
        <Text numberOfLines={2} tone="muted" variant="caption">
          {second}
        </Text>
      </View>
    </>
  );
  return (
    <View style={styles.row}>
      {onPress === undefined ? (
        <View style={[styles.song, dim && styles.dim]}>{song}</View>
      ) : (
        <Pressable
          accessibilityHint="Shows more of it"
          accessibilityLabel={`${track.name}${explicitSaid(track)}, ${second}`}
          accessibilityRole="button"
          onPress={onPress}
          style={({ pressed }) => [styles.song, dim && styles.dim, pressed && styles.pressed]}
        >
          {song}
        </Pressable>
      )}
      {children}
    </View>
  );
}

/** Rows that stand where songs are still loading. */
export function SongRowsLoading({ rows = 5, cover = 48 }: { rows?: number; cover?: number }) {
  return (
    <View accessibilityLabel="Loading songs" accessibilityRole="progressbar" accessible style={styles.loading}>
      {Array.from({ length: rows }, (_, at) => (
        <View key={at} style={styles.row}>
          <Skeleton height={cover} radius={radius.s} width={cover} />
          <View style={styles.text}>
            <Skeleton height={14} width="60%" />
            <Skeleton height={10} width="40%" />
          </View>
        </View>
      ))}
    </View>
  );
}

const styles = StyleSheet.create({
  row: { flexDirection: "row", alignItems: "center", gap: 12, minHeight: 64, paddingVertical: 6 },
  song: { flex: 1, flexDirection: "row", alignItems: "center", gap: 12 },
  text: { flex: 1, gap: 4 },
  dim: { opacity: 0.45 },
  pressed: { opacity: 0.7 },
  loading: { gap: 4 },
});
