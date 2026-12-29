import type { Contender, Duel } from "fissa-node";
import { Image, Pressable, StyleSheet, View } from "react-native";

import { explicitSaid, SongName } from "@/components/Explicit";
import { Icon } from "@/components/Icon";
import { artistsOf } from "@/components/party/words";
import { Text } from "@/components/Text";
import { personName, useNow } from "@/lib/format";
import { font, gradient, radius, useColors } from "@/lib/theme";

/** A pick sent later than this before the end may reach the player too late. */
const LAST_CALL_MS = 400;

interface Props {
  duel: Duel;
  onPick: (track: string) => void;
  /** Why the last pick was refused, if it was. */
  problem?: string | null;
  /** How tall each song is. Default 176. */
  height?: number;
}

/**
 * The duel that is open: two songs, a countdown, one tap. The member's pick
 * is marked and can be changed until the time is up; once they picked, each
 * song shows its share.
 */
export function DuelStage({ duel, onPick, problem = null, height = 176 }: Props) {
  const color = useColors();
  const now = useNow(250);
  // The end is on the player's clock, which can differ a little from ours.
  const left = duel.closesAtMs - now;
  const open = left > LAST_CALL_MS;
  const seconds = Math.max(0, Math.ceil(left / 1000));
  const picked = duel.myPick !== null;

  const side = (contender: Contender) => {
    const { track } = contender;
    const mine = duel.myPick === track.id;
    const by = contender.addedByMe ? "your song" : `by ${personName(contender.addedByName)}`;
    return (
      <Pressable
        accessibilityHint={open ? (mine ? undefined : "Picks this song") : "The duel is closing"}
        accessibilityLabel={
          `${mine ? "Your pick: " : "Pick "}${track.name}${explicitSaid(track)}, ${artistsOf(track)}, ${by}` +
          (picked ? `, ${contender.percent} percent` : "")
        }
        accessibilityRole="button"
        accessibilityState={{ selected: mine, disabled: !open }}
        disabled={!open}
        onPress={() => onPick(track.id)}
        style={({ pressed }) => [
          styles.side,
          { height, backgroundColor: color.gradient[0], backgroundImage: gradient(color) },
          pressed && styles.pressed,
        ]}
      >
        {track.image !== null && (
          <Image accessibilityIgnoresInvertColors source={{ uri: track.image }} style={StyleSheet.absoluteFill} />
        )}
        {/* Darker at the bottom, where the words are. */}
        <View
          style={[
            StyleSheet.absoluteFill,
            {
              backgroundColor: `${color.background}90`,
              backgroundImage: `linear-gradient(180deg, ${color.background}40, ${color.background}E6)`,
            },
          ]}
        />
        {picked && !mine && <View style={[StyleSheet.absoluteFill, { backgroundColor: `${color.background}70` }]} />}
        <View style={styles.words}>
          {mine && (
            <View style={[styles.pick, { backgroundColor: color.accent }]}>
              <Icon color={color.onAccent} name="check" size={12} />
              <Text tone="onAccent" variant="captionStrong">
                your pick
              </Text>
            </View>
          )}
          <View style={styles.line}>
            <View style={styles.fill}>
              <SongName lines={2} track={track} variant="display" />
              <Text numberOfLines={1} tone="muted" variant="small">
                {artistsOf(track)} · {by}
              </Text>
            </View>
            {picked ? (
              <Text style={[styles.percent, { color: color.accent }]}>{contender.percent}%</Text>
            ) : (
              open && (
                <View style={[styles.tap, { borderColor: color.text }]}>
                  <Text variant="captionStrong">Pick</Text>
                </View>
              )
            )}
          </View>
        </View>
      </Pressable>
    );
  };

  const called = duel.calledByName === null ? "Song duel" : `Song duel · called by ${personName(duel.calledByName)}`;
  return (
    <View style={styles.all}>
      <View style={styles.head}>
        <Icon color={color.accent} name="zap" size={16} />
        <Text accessibilityRole="header" numberOfLines={1} variant="strong" style={styles.fill}>
          {called}
        </Text>
        <Text tone="muted" variant="caption">
          {picked ? "Tap the other to change" : "The winner plays next"}
        </Text>
      </View>
      <View style={[styles.duel, { borderColor: color.line }]}>
        {side(duel.a)}
        <View style={[styles.divider, { backgroundColor: color.background }]} />
        {side(duel.b)}
        <View style={styles.middle}>
          <View
            accessibilityLabel={open ? `${seconds} seconds left` : "Counting the picks"}
            accessibilityLiveRegion="polite"
            accessible
            style={[styles.clock, { backgroundColor: color.light, borderColor: color.background }]}
          >
            {open ? (
              <Text style={[styles.seconds, { color: color.onLight }]}>{seconds}s</Text>
            ) : (
              <Icon color={color.onLight} name="more-horizontal" size={24} />
            )}
          </View>
        </View>
      </View>
      {problem !== null && (
        <Text accessibilityRole="alert" center tone="problem" variant="small">
          {problem}
        </Text>
      )}
      {!open && (
        <Text center tone="muted" variant="small">
          Counting the picks…
        </Text>
      )}
    </View>
  );
}

const CLOCK = 68;

const styles = StyleSheet.create({
  all: { gap: 10 },
  head: { flexDirection: "row", alignItems: "center", gap: 8 },
  fill: { flex: 1 },
  duel: { borderRadius: radius.xxl, borderWidth: 1, overflow: "hidden" },
  side: { justifyContent: "flex-end", overflow: "hidden" },
  divider: { height: 3 },
  words: { padding: 16, gap: 8 },
  line: { flexDirection: "row", alignItems: "flex-end", gap: 12 },
  pick: {
    flexDirection: "row",
    alignItems: "center",
    alignSelf: "flex-start",
    gap: 4,
    borderRadius: radius.pill,
    paddingHorizontal: 10,
    paddingVertical: 5,
  },
  percent: { fontFamily: font.bold, fontSize: 24, lineHeight: 29, fontVariant: ["tabular-nums"] },
  tap: { borderWidth: 1.5, borderRadius: radius.pill, paddingHorizontal: 14, paddingVertical: 7 },
  // The songs under it stay pressable.
  middle: {
    position: "absolute",
    top: 0,
    right: 0,
    bottom: 0,
    left: 0,
    alignItems: "center",
    justifyContent: "center",
    pointerEvents: "none",
  },
  clock: {
    width: CLOCK,
    height: CLOCK,
    borderRadius: CLOCK / 2,
    borderWidth: 4,
    alignItems: "center",
    justifyContent: "center",
  },
  seconds: { fontFamily: font.bold, fontSize: 22, lineHeight: 27, fontVariant: ["tabular-nums"] },
  pressed: { opacity: 0.85 },
});
