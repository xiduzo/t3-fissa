import type { Track, View as PartyView } from "fissa-node";
import { useState } from "react";
import { FlatList, Pressable, StyleSheet, View } from "react-native";

import { Button } from "@/components/Button";
import { Cover } from "@/components/Cover";
import { explicitSaid, SongName } from "@/components/Explicit";
import { Icon } from "@/components/Icon";
import { Screen } from "@/components/Screen";
import { SpotifyLink } from "@/components/SpotifyLink";
import { Text, Title } from "@/components/Text";
import { timeOfDay, until, useNow } from "@/lib/format";
import { space, useColors } from "@/lib/theme";

import { songs, votes } from "./words";

/** A song that starts within this long says when. */
const SOON_MS = 10 * 60_000;

interface Props {
  party: PartyView;
  /** The song the member wanted to add. */
  track: Track;
  /** Takes the chosen song of the member out and adds `track` in its place. */
  onSwap: (takeOut: string) => void;
  /** Back to the songs, with nothing changed. */
  onBack: () => void;
  busy: boolean;
  /** Why the swap failed, if it did. */
  problem: string | null;
}

/** "You've used your 5 songs this hour": swap one of your own, or wait. */
export function OutOfSpots({ party, track, onSwap, onBack, busy, problem }: Props) {
  const color = useColors();
  const now = useNow(15_000);
  const [chosen, setChosen] = useState<string | null>(null);

  const mine = party.queue
    .map((waiting, at) => ({ waiting, place: at + 1 }))
    .filter(({ waiting }) => waiting.addedByMe);
  // The one to let go by default: the lowest score, and of those the last in line.
  const weakest = mine.reduce<(typeof mine)[number] | undefined>(
    (worst, each) => (worst === undefined || each.waiting.score <= worst.waiting.score ? each : worst),
    undefined,
  );
  const picked = mine.some(({ waiting }) => waiting.track.id === chosen) ? chosen : (weakest?.waiting.track.id ?? null);

  const frees = party.spots.freesAtMs;
  const wait = frees === null ? "wait for a new spot" : `wait for a new spot at ${timeOfDay(frees)}`;
  const body =
    mine.length > 0
      ? `Swap one of your songs for ${track.name}, or ${wait}.`
      : frees === null
        ? "None of your songs wait in the queue, so there is nothing to swap. A new spot opens within the hour."
        : `None of your songs wait in the queue, so there is nothing to swap. A new spot opens at ${timeOfDay(frees)}.`;

  return (
    <Screen
      footer={
        <>
          {problem !== null && (
            <Text accessibilityRole="alert" center tone="problem" variant="small">
              {problem}
            </Text>
          )}
          {picked !== null && (
            <Button busy={busy} icon="repeat" onPress={() => onSwap(picked)} title={`Swap for ${track.name}`} />
          )}
          <Button
            kind={picked === null ? "primary" : "ghost"}
            onPress={onBack}
            title={picked === null ? "Back to the songs" : "Keep my songs"}
          />
        </>
      }
    >
      <FlatList
        contentContainerStyle={styles.list}
        data={mine}
        keyExtractor={({ waiting }) => waiting.track.id}
        ListHeaderComponent={
          <View style={styles.head}>
            <View style={[styles.circle, { backgroundColor: color.raised }]}>
              <Icon color={color.warning} name="music" size={28} />
            </View>
            <Title>You've used your {songs(party.spots.limit)} this hour</Title>
            <Text tone="muted">{body}</Text>
            {mine.length > 0 && <SpotifyLink />}
          </View>
        }
        renderItem={({ item: { waiting, place } }) => {
          const on = waiting.track.id === picked;
          const soon = party.nowPlaying !== null && waiting.startsAtMs - now < SOON_MS;
          const second = [`#${place}`, votes(waiting.score), soon ? `plays ${until(waiting.startsAtMs, now)}` : ""]
            .filter((part) => part !== "")
            .join(" · ");
          return (
            <Pressable
              accessibilityLabel={`Swap out ${waiting.track.name}${explicitSaid(waiting.track)}, ${second}`}
              accessibilityRole="radio"
              accessibilityState={{ checked: on, disabled: busy }}
              disabled={busy}
              onPress={() => setChosen(waiting.track.id)}
              style={({ pressed }) => [styles.row, pressed && styles.pressed]}
            >
              <Cover size={44} uri={waiting.track.image} />
              <View style={styles.text}>
                <SongName track={waiting.track} />
                <Text numberOfLines={1} tone="muted" variant="caption">
                  {second}
                </Text>
              </View>
              <View
                style={[styles.radio, { borderColor: color.accent }, on && { backgroundColor: color.accent }]}
              >
                {on && <Icon color={color.onAccent} name="check" size={14} />}
              </View>
            </Pressable>
          );
        }}
        showsVerticalScrollIndicator={false}
        style={styles.fill}
      />
    </Screen>
  );
}

const styles = StyleSheet.create({
  fill: { flex: 1 },
  list: { paddingBottom: space.l },
  head: { gap: space.m, paddingTop: space.l, paddingBottom: space.m },
  circle: { width: 72, height: 72, borderRadius: 36, alignItems: "center", justifyContent: "center" },
  row: { flexDirection: "row", alignItems: "center", gap: 12, minHeight: 64, paddingVertical: 10 },
  text: { flex: 1, gap: 4 },
  radio: {
    width: 26,
    height: 26,
    borderRadius: 13,
    borderWidth: 2,
    alignItems: "center",
    justifyContent: "center",
  },
  pressed: { opacity: 0.7 },
});
