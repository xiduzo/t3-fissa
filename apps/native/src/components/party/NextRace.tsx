import type { Playing, Vote, Waiting } from "fissa-node";
import { Pressable, StyleSheet, View } from "react-native";

import { Card } from "@/components/Card";
import { Cover } from "@/components/Cover";
import { explicitSaid, SongName } from "@/components/Explicit";
import { Icon } from "@/components/Icon";
import { Text } from "@/components/Text";
import { clock, personName, useNow } from "@/lib/format";
import { radius, useColors } from "@/lib/theme";

import { signed } from "./words";

/** The race shows when the song that plays has this long left. */
const WINDOW_MS = 90_000;

interface Props {
  playing: Playing | null;
  queue: readonly Waiting[];
  onVote: (track: string, vote: Vote) => void;
}

function behind(waiting: Waiting, place: number, leader: Waiting): string {
  if (!waiting.addedByMe) {
    return `added by ${personName(waiting.addedByName)}`;
  }
  if (place === 0) {
    return "your song · in the lead";
  }
  const gap = leader.score - waiting.score;
  if (gap <= 0) {
    return "your song · level with the lead";
  }
  return `your song · ${gap} ${gap === 1 ? "vote" : "votes"} behind`;
}

/**
 * "Who plays next?": the three songs at the top of the queue while the song
 * that plays runs out, with a button to push each of the first two.
 */
export function NextRace({ playing, queue, onVote }: Props) {
  const color = useColors();
  const now = useNow(1000);
  const leader = queue[0];
  if (playing === null || leader === undefined || queue.length < 2) {
    return null;
  }
  const left = playing.startedAtMs + playing.durationMs - now;
  if (left <= 0 || left > WINDOW_MS) {
    return null;
  }

  const top = queue.slice(0, 3);
  const most = Math.max(leader.score, 1);
  const pushed = top.slice(0, 2);
  // The loud button is for the member's own song, or else for the leader.
  const loud = pushed.find((waiting) => waiting.addedByMe) ?? leader;

  return (
    <Card gap={14} padding={16}>
      <View style={styles.head}>
        <View style={styles.fill}>
          <Text accessibilityRole="header" variant="subhead">
            Who plays next?
          </Text>
          <Text numberOfLines={1} tone="muted" variant="caption">
            Decided when {playing.track.name} ends
          </Text>
        </View>
        <View
          accessibilityLabel={`${Math.ceil(left / 1000)} seconds left`}
          accessible
          style={[styles.countdown, { backgroundColor: color.accent }]}
        >
          <Text tone="onAccent" variant="strong" style={styles.numbers}>
            {clock(left)}
          </Text>
        </View>
      </View>

      {top.map((waiting, place) => (
        <View
          accessibilityLabel={`${waiting.track.name}${explicitSaid(waiting.track)}, score ${waiting.score}, ${behind(waiting, place, leader)}`}
          accessible
          key={waiting.track.id}
          style={styles.row}
        >
          <Cover size={48} uri={waiting.track.image} />
          <View style={styles.text}>
            <View style={styles.name}>
              <View style={styles.fill}>
                <SongName track={waiting.track} />
              </View>
              <Text tone={place === 0 ? "accent" : "text"} variant="strong" style={styles.numbers}>
                {signed(waiting.score)}
              </Text>
            </View>
            <View style={[styles.bar, { backgroundColor: color.raised }]}>
              <View
                style={[
                  styles.bar,
                  {
                    width: `${Math.min(Math.max(waiting.score / most, 0.04), 1) * 100}%`,
                    backgroundColor: place === 0 ? color.accent : waiting.addedByMe ? color.tintLine : color.faint,
                  },
                ]}
              />
            </View>
            <Text numberOfLines={1} tone="muted" variant="caption">
              {behind(waiting, place, leader)}
            </Text>
          </View>
        </View>
      ))}

      <View style={styles.buttons}>
        {pushed.map((waiting) => {
          const voted = waiting.myVote === "up";
          const main = waiting === loud;
          return (
            <Pressable
              accessibilityLabel={`Push ${waiting.track.name} up`}
              accessibilityRole="button"
              accessibilityState={{ selected: voted }}
              key={waiting.track.id}
              onPress={() => onVote(waiting.track.id, voted ? "cleared" : "up")}
              style={({ pressed }) => [
                styles.push,
                { backgroundColor: main ? color.accent : color.raised },
                pressed && styles.pressed,
              ]}
            >
              <Icon color={main ? color.onAccent : color.text} name={voted ? "check" : "arrow-up"} size={14} />
              <Text numberOfLines={1} tone={main ? "onAccent" : "text"} variant="captionStrong" style={styles.shrink}>
                {waiting.track.name}
              </Text>
            </Pressable>
          );
        })}
      </View>
    </Card>
  );
}

const styles = StyleSheet.create({
  head: { flexDirection: "row", alignItems: "center", gap: 12 },
  fill: { flex: 1 },
  shrink: { flexShrink: 1 },
  countdown: { borderRadius: radius.pill, paddingHorizontal: 12, paddingVertical: 8 },
  numbers: { fontVariant: ["tabular-nums"] },
  row: { flexDirection: "row", alignItems: "center", gap: 12 },
  text: { flex: 1, gap: 5 },
  name: { flexDirection: "row", alignItems: "baseline", gap: 8 },
  bar: { height: 6, borderRadius: 3 },
  buttons: { flexDirection: "row", gap: 8 },
  push: {
    flex: 1,
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "center",
    gap: 6,
    minHeight: 44,
    borderRadius: radius.pill,
    paddingHorizontal: 14,
  },
  pressed: { opacity: 0.75 },
});
