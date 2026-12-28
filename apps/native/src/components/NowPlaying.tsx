import type { Playing } from "fissa-node";
import { useEffect, useState } from "react";
import { Image, StyleSheet, View } from "react-native";

import { radius, space, useColors } from "@/lib/theme";

import { Cover } from "./Cover";
import { EmptyState } from "./EmptyState";
import type { IconName } from "./Icon";
import { ProgressBar } from "./ProgressBar";
import { Text } from "./Text";

function clock(ms: number): string {
  const seconds = Math.max(0, Math.floor(ms / 1000));
  return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`;
}

interface Action {
  title: string;
  onPress: () => void;
  icon?: IconName;
}

interface Props {
  playing: Playing | null;
  /** How many tracks wait in the queue. */
  waiting: number;
  /** Width of the cover. The card on a phone uses 104. */
  cover: number;
  /** Who added what plays: "by Ayo" after the artists. */
  addedByName?: string;
  /**
   * `card`: cover beside the text, as on a phone. `stack`: a large cover
   * with the text under it, as on a tablet. Default: `card` up to a cover of
   * 140, `stack` above.
   */
  layout?: "card" | "stack";
  /** What the member can do when nothing plays and nothing waits. */
  emptyAction?: Action;
  emptySecondary?: Action;
}

/** What plays now, with how far along it is. */
export function NowPlaying({ playing, waiting, cover, addedByName, layout, emptyAction, emptySecondary }: Props) {
  const color = useColors();
  const [now, setNow] = useState(Date.now());
  useEffect(() => {
    const tick = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(tick);
  }, []);

  if (playing === null) {
    return (
      <EmptyState
        action={waiting === 0 ? emptyAction : undefined}
        body={
          waiting === 0
            ? "Add a song to get the party going."
            : "The queue is ready. It starts when the speaker does."
        }
        boxed
        icon="music"
        secondary={waiting === 0 ? emptySecondary : undefined}
        title={waiting === 0 ? "The dancefloor is empty" : "Quiet in here"}
      />
    );
  }

  // The start time is the player's clock, which can differ a little from ours.
  const played = Math.min(Math.max(now - playing.startedAtMs, 0), playing.durationMs);
  const part = playing.durationMs === 0 ? 0 : played / playing.durationMs;
  const by = [playing.track.artists.join(", "), addedByName ? `by ${addedByName}` : ""]
    .filter((text) => text !== "")
    .join(" · ");
  const progress = `${clock(played)} of ${clock(playing.durationMs)}`;

  if ((layout ?? (cover > 140 ? "stack" : "card")) === "stack") {
    return (
      <View style={styles.stack}>
        <View style={styles.shadow}>
          <Cover uri={playing.track.image} size={cover} radius={radius.xxl} />
        </View>
        <View style={styles.stackText}>
          <Text variant="captionStrong" tone="accent" style={styles.eyebrow}>
            NOW PLAYING
          </Text>
          <Text numberOfLines={2} variant="headline">
            {playing.track.name}
          </Text>
          <Text numberOfLines={1} variant="small" style={styles.by}>
            {by}
          </Text>
        </View>
        <ProgressBar label={progress} value={part} />
        <View style={styles.times}>
          <Text variant="caption" tone="muted" style={styles.time}>
            {clock(played)}
          </Text>
          <Text variant="caption" tone="muted" style={styles.time}>
            {clock(playing.durationMs)}
          </Text>
        </View>
      </View>
    );
  }

  return (
    <View style={[styles.card, { borderColor: color.line, backgroundColor: color.background }]}>
      {playing.track.image !== null && (
        <Image
          accessibilityIgnoresInvertColors
          blurRadius={24}
          source={{ uri: playing.track.image }}
          style={StyleSheet.absoluteFill}
        />
      )}
      <View style={[StyleSheet.absoluteFill, { backgroundColor: `${color.background}D0` }]} />
      <View style={styles.shadow}>
        <Cover uri={playing.track.image} size={cover} radius={radius.l} />
      </View>
      <View style={styles.cardText}>
        <Text variant="captionStrong" tone="accent" style={styles.eyebrow}>
          NOW PLAYING
        </Text>
        <Text numberOfLines={2} variant="headline">
          {playing.track.name}
        </Text>
        <Text numberOfLines={1} variant="small" style={styles.by}>
          {by}
        </Text>
        <View style={styles.progress}>
          <View style={styles.fill}>
            <ProgressBar label={progress} value={part} />
          </View>
          <Text variant="caption" style={[styles.time, styles.elapsed]}>
            {clock(played)}
          </Text>
        </View>
      </View>
    </View>
  );
}

const styles = StyleSheet.create({
  card: {
    flexDirection: "row",
    alignItems: "center",
    gap: 14,
    padding: 14,
    borderRadius: radius.xxl,
    borderWidth: 1,
    overflow: "hidden",
  },
  shadow: { borderRadius: radius.l, boxShadow: "0 8px 20px rgba(0, 0, 0, 0.5)" },
  cardText: { flex: 1, gap: 4 },
  eyebrow: { fontSize: 10, lineHeight: 12, letterSpacing: 0.4 },
  by: { color: "#FFFFFFB0" },
  progress: { flexDirection: "row", alignItems: "center", gap: 8, paddingTop: 6 },
  fill: { flex: 1 },
  time: { fontVariant: ["tabular-nums"] },
  elapsed: { fontSize: 11, color: "#FFFFFFA0" },
  stack: { alignItems: "center", gap: space.s },
  stackText: { alignSelf: "stretch", alignItems: "center", gap: 4, marginTop: space.m },
  times: { alignSelf: "stretch", flexDirection: "row", justifyContent: "space-between" },
});
