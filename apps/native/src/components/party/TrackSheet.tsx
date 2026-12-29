import type { Shop, Vote, Waiting } from "fissa-node";
import { Pressable, StyleSheet, View } from "react-native";

import { Cover } from "@/components/Cover";
import { Icon } from "@/components/Icon";
import { TrackSpends } from "@/components/points/TrackSpends";
import { Row } from "@/components/Row";
import { Sheet } from "@/components/Sheet";
import { SpotifyLink } from "@/components/SpotifyLink";
import { Text } from "@/components/Text";
import { clock, personName } from "@/lib/format";
import { radius, useColors } from "@/lib/theme";

import { useLast } from "./useLast";
import { artistsOf } from "./words";

interface Props {
  /** The song to look at. Null closes the sheet. */
  waiting: Waiting | null;
  /** Its place in the queue, from 1. */
  place: number;
  onClose: () => void;
  onVote: (track: string, vote: Vote) => void;
  /** Present when the member may take this song out: it is theirs, or they host. */
  onTakeOut?: (track: string) => void;
  /** Present when a link to the member's own songs makes sense here. */
  onYourSongs?: () => void;
  /**
   * What points buy and how many the member has. With these, the sheet of
   * one of the member's own songs offers to spend them on it.
   */
  shop?: Shop;
  points?: number;
}

/** A closer look at one waiting song: push it up or down, or take it out. */
export function TrackSheet({ waiting, place, onClose, onVote, onTakeOut, onYourSongs, shop, points }: Props) {
  const color = useColors();
  // The song and its place stay on the sheet while it slides away.
  const shown = useLast(waiting);
  const at = useLast(waiting === null ? null : place);
  if (shown === null) {
    return null;
  }
  const { track, myVote } = shown;
  const mine = shown.addedByMe;

  const push = (vote: "up" | "down") => {
    const chosen = myVote === vote;
    const main = vote === "up";
    const ink = main ? color.onAccent : color.text;
    return (
      <Pressable
        accessibilityLabel={`Push ${track.name} ${vote}`}
        accessibilityRole="button"
        accessibilityState={{ selected: chosen }}
        onPress={() => onVote(track.id, chosen ? "cleared" : vote)}
        style={({ pressed }) => [
          styles.push,
          { backgroundColor: main ? color.accent : color.raised, borderColor: chosen ? color.text : "transparent" },
          pressed && styles.pressed,
        ]}
      >
        <Icon color={ink} name={chosen ? "check" : main ? "arrow-up" : "arrow-down"} size={24} />
        <Text tone={main ? "onAccent" : "text"} variant="strong">
          {chosen ? `Pushed ${vote}` : `Push it ${vote}`}
        </Text>
      </Pressable>
    );
  };

  return (
    <Sheet onClose={onClose} tone="dark" visible={waiting !== null}>
      <View style={styles.song}>
        <Cover size={88} uri={track.image} />
        <View style={styles.text}>
          <Text accessibilityRole="header" numberOfLines={2} variant="headline">
            {track.name}
          </Text>
          <Text numberOfLines={1} tone="muted" variant="body">
            {artistsOf(track)} · {clock(track.durationMs)}
          </Text>
          <Text numberOfLines={1} tone="muted" variant="small">
            {mine ? "added by you" : `added by ${personName(shown.addedByName)}`} ·{" "}
            {at === 1 ? "#1 next" : `#${at ?? place} in the queue`}
          </Text>
          <View style={styles.spotify}>
            <SpotifyLink track={track.id} />
          </View>
        </View>
      </View>

      <View style={styles.pushes}>
        {push("up")}
        {push("down")}
      </View>

      {mine && shop !== undefined && points !== undefined && (
        <TrackSpends key={track.id} points={points} shop={shop} waiting={shown} />
      )}

      {(onTakeOut !== undefined || onYourSongs !== undefined) && (
        <View style={[styles.more, { borderTopColor: color.line }]}>
          {onYourSongs !== undefined && (
            <Row
              divider={onTakeOut !== undefined}
              hint="See when each one plays"
              icon="music"
              iconKind="circle"
              label="Your songs"
              large
              onPress={onYourSongs}
            />
          )}
          {onTakeOut !== undefined && (
            <Row
              divider={false}
              hint={mine ? "You get your spot back" : "It leaves the queue for everyone"}
              icon="trash-2"
              iconKind="circle"
              label="Take it out"
              large
              onPress={() => onTakeOut(track.id)}
            />
          )}
        </View>
      )}
    </Sheet>
  );
}

const styles = StyleSheet.create({
  song: { flexDirection: "row", alignItems: "center", gap: 16 },
  text: { flex: 1, gap: 4 },
  spotify: { paddingTop: 6 },
  pushes: { flexDirection: "row", gap: 8 },
  push: {
    flex: 1,
    alignItems: "center",
    justifyContent: "center",
    gap: 8,
    height: 88,
    borderRadius: radius.xxl,
    borderWidth: 2,
  },
  more: { borderTopWidth: 1, paddingTop: 4 },
  pressed: { opacity: 0.75 },
});
