import type { Track } from "fissa-node";
import type { ReactNode } from "react";
import { StyleSheet, View } from "react-native";

import { Cover } from "@/components/Cover";
import { Skeleton } from "@/components/Skeleton";
import { Text } from "@/components/Text";
import { radius } from "@/lib/theme";

interface Props {
  track: Pick<Track, "name" | "image">;
  /** The line under the name: "The Killers · already queued at #2". */
  second: string;
  /** Width of the cover. Default 48. */
  cover?: number;
  /** Greyed out: the room's rules refuse this song. */
  dim?: boolean;
  /** What the member can do with it, at the right end. */
  children?: ReactNode;
}

/** A song that is not in the queue view: a search result, a suggestion, a pick. */
export function SongRow({ track, second, cover = 48, dim = false, children }: Props) {
  return (
    <View style={styles.row}>
      <View style={[styles.song, dim && styles.dim]}>
        <Cover size={cover} uri={track.image} />
        <View style={styles.text}>
          <Text numberOfLines={1} variant="item">
            {track.name}
          </Text>
          <Text numberOfLines={2} tone="muted" variant="caption">
            {second}
          </Text>
        </View>
      </View>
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
  loading: { gap: 4 },
});
