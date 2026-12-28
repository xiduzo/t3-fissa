import type { Playing } from "fissa-node";
import { useEffect, useState } from "react";
import { StyleSheet, Text, View } from "react-native";

import { type Colors, space, useStyles } from "@/lib/theme";

import { Cover } from "./Cover";

function clock(ms: number): string {
  const seconds = Math.max(0, Math.floor(ms / 1000));
  return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`;
}

interface Props {
  playing: Playing | null;
  /** How many tracks wait in the queue. */
  waiting: number;
  cover: number;
}

/** What plays now, with how far along it is. */
export function NowPlaying({ playing, waiting, cover }: Props) {
  const styles = useStyles(themed);
  const [now, setNow] = useState(Date.now());
  useEffect(() => {
    const tick = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(tick);
  }, []);

  if (playing === null) {
    return (
      <View style={styles.card}>
        <Cover uri={null} size={cover} />
        <Text style={styles.name}>Quiet in here 🦗</Text>
        <Text style={styles.artists}>
          {waiting === 0
            ? "Add a track to get the party going."
            : "The queue is ready. It starts when a device plays it."}
        </Text>
      </View>
    );
  }

  // The start time is the player's clock, which can differ a little from ours.
  const played = Math.min(Math.max(now - playing.startedAtMs, 0), playing.durationMs);
  const part = playing.durationMs === 0 ? 0 : played / playing.durationMs;

  return (
    <View style={styles.card}>
      <Cover uri={playing.track.image} size={cover} />
      <Text numberOfLines={2} style={styles.name}>
        {playing.track.name}
      </Text>
      <Text numberOfLines={1} style={styles.artists}>
        {playing.track.artists.join(", ")}
      </Text>
      <View
        accessibilityLabel={`${clock(played)} of ${clock(playing.durationMs)}`}
        accessibilityRole="progressbar"
        style={styles.bar}
      >
        <View style={[styles.done, { width: `${part * 100}%` }]} />
      </View>
      <View style={styles.times}>
        <Text style={styles.time}>{clock(played)}</Text>
        <Text style={styles.time}>{clock(playing.durationMs)}</Text>
      </View>
    </View>
  );
}

const themed = (color: Colors) =>
  StyleSheet.create({
    card: { alignItems: "center", gap: space.s },
    name: {
      color: color.text,
      fontSize: 22,
      fontWeight: "700",
      textAlign: "center",
      marginTop: space.s,
    },
    artists: { color: color.muted, fontSize: 16, textAlign: "center" },
    bar: {
      alignSelf: "stretch",
      height: 4,
      borderRadius: 2,
      backgroundColor: color.raised,
      marginTop: space.s,
      overflow: "hidden",
    },
    done: { height: 4, backgroundColor: color.accent },
    times: { alignSelf: "stretch", flexDirection: "row", justifyContent: "space-between" },
    time: { color: color.muted, fontSize: 12, fontVariant: ["tabular-nums"] },
  });
