import { Redirect, router } from "expo-router";
import * as fissa from "fissa-node";
import { useState } from "react";
import { FlatList, Pressable, StyleSheet, View } from "react-native";

import { Banner } from "@/components/Banner";
import { Button } from "@/components/Button";
import { Cover } from "@/components/Cover";
import { EmptyState } from "@/components/EmptyState";
import { IconButton } from "@/components/IconButton";
import { SongRowsLoading } from "@/components/party/SongRow";
import { TrackSheet } from "@/components/party/TrackSheet";
import { artistsOf, refusal, songs, votes } from "@/components/party/words";
import { isPending, offerProblem, points as count, spendRefusal } from "@/components/points/words";
import { ProgressBar } from "@/components/ProgressBar";
import { Screen } from "@/components/Screen";
import { Text, Title } from "@/components/Text";
import { timeOfDay, until, useNow } from "@/lib/format";
import { act, useParty } from "@/lib/party";
import { space } from "@/lib/theme";

const HOUR_MS = 60 * 60_000;
/** More spots than this are drawn as one bar instead of a piece each. */
const MOST_PIECES = 10;

function back() {
  if (router.canGoBack()) {
    router.back();
  } else {
    router.replace("/party");
  }
}

/** "Your songs": the member's spots this hour and when each of their songs plays. */
export default function Songs() {
  const party = useParty();
  const now = useNow(15_000);
  const [opened, setOpened] = useState<string | null>(null);
  const [problem, setProblem] = useState<string | null>(null);

  if (party === null) {
    return (
      <Screen gap={space.m}>
        <Head />
        <SongRowsLoading cover={56} rows={3} />
      </Screen>
    );
  }
  if (party.over) {
    return <Redirect href="/recap" />;
  }
  if (party.invite === null) {
    return <Redirect href="/" />;
  }

  const attempt = (action: () => Promise<unknown>) => {
    setProblem(null);
    act(action).catch((error: unknown) => setProblem(refusal(error)));
  };
  // Back to the tabs, on the one for adding.
  const add = () => router.dismissTo("/add");

  const mine = party.queue
    .map((waiting, at) => ({ waiting, place: at + 1 }))
    .filter(({ waiting }) => waiting.addedByMe);
  const openedSong = mine.find(({ waiting }) => waiting.track.id === opened) ?? null;

  const { used, limit, freesAtMs } = party.spots;
  // The host fills the queue, so the limit is not for them.
  const limited = !party.isHost && limit > 0;
  const left = Math.max(limit - used, 0);
  const closed = party.ending !== null;
  const opens = freesAtMs === null ? "within the hour" : `at ${timeOfDay(freesAtMs)}`;
  // Out of spots: points buy one more.
  const extra = party.shop.offers.find((offer) => offer.what === "extraSpot");
  const extraOnItsWay = isPending(party.shop, "extraSpot", null);
  const whyNoExtra = extra === undefined ? null : offerProblem(extra, party.points, null);

  /** When a song plays, said loosely. Null when that is too far off to say. */
  const plays = (waiting: fissa.Waiting, place: number): string | null => {
    if (party.nowPlaying === null || waiting.startsAtMs - now > HOUR_MS) {
      return null;
    }
    return place === 1 ? "up next" : until(waiting.startsAtMs, now);
  };

  const spots = limited ? (
    <View style={styles.spots}>
      <View style={styles.spotsHead}>
        <Text variant="item">Your spots this hour</Text>
        <Text tone="accent" variant="captionStrong">
          {Math.min(used, limit)} of {limit} used
        </Text>
      </View>
      <ProgressBar
        height={8}
        label={`${Math.min(used, limit)} of ${limit} spots used`}
        segments={limit <= MOST_PIECES ? limit : undefined}
        value={used / limit}
      />
      {left === 0 && (
        <Text tone="muted" variant="caption">
          A new spot opens {opens}.
        </Text>
      )}
      {left === 0 && !closed && extra !== undefined && (
        <View style={styles.extra}>
          {whyNoExtra === null && !extraOnItsWay && (
            <Button
              icon="plus-circle"
              kind="quiet"
              label={`Get an extra spot for ${count(extra.price)}`}
              onPress={() => {
                setProblem(null);
                act(() => fissa.spend("extraSpot")).catch((error: unknown) => setProblem(spendRefusal(error)));
              }}
              size="small"
              title={`Extra spot · ${count(extra.price)}`}
            />
          )}
          <Text tone="muted" variant="caption" style={styles.fill}>
            {extraOnItsWay
              ? "Your extra spot is on its way: it opens when the phone that plays the music says yes."
              : whyNoExtra === null
                ? `Or use your points: you have ${party.points}.`
                : `Points buy an extra spot. ${whyNoExtra}`}
          </Text>
        </View>
      )}
    </View>
  ) : (
    <Text tone="muted" variant="small">
      {party.isHost ? "As the host you can add as many songs as you like." : "This room has no limit on songs."}
    </Text>
  );

  const footer =
    mine.length === 0 ? undefined : closed ? (
      <Text center tone="muted" variant="small">
        The fissa is wrapping up. No new songs tonight.
      </Text>
    ) : (
      <Button
        icon={limited && left === 0 ? "repeat" : "plus"}
        onPress={add}
        title={
          !limited
            ? "Add more songs"
            : left === 0
              ? "Swap a song"
              : `Add ${left} more ${left === 1 ? "song" : "songs"}`
        }
      />
    );

  return (
    <Screen footer={footer} gap={space.m}>
      <Head />
      {problem !== null && (
        <Banner
          action={{ title: "OK", onPress: () => setProblem(null) }}
          icon="alert-circle"
          kind="problem"
          title={problem}
        />
      )}
      {spots}
      {mine.length === 0 ? (
        <EmptyState
          action={closed ? undefined : { title: "Find songs that fit", onPress: add }}
          body={
            closed
              ? "The fissa is wrapping up. No new songs tonight."
              : !limited
                ? "Add as many as you like."
                : left > 0
                  ? `You can add ${songs(left)} this hour.`
                  : `You've used your ${songs(limit)} this hour. A new spot opens ${opens}.`
          }
          icon="music"
          title="Nothing of yours in the queue"
        />
      ) : (
        <FlatList
          contentContainerStyle={styles.list}
          data={mine}
          keyExtractor={({ waiting }) => waiting.track.id}
          renderItem={({ item: { waiting, place } }) => {
            const when = plays(waiting, place);
            // A song far back with no votes is the first the room lets go.
            const needsVotes = waiting.score <= 0 && place > 5;
            const second = `${artistsOf(waiting.track)} · #${place}${needsVotes ? " · needs votes" : ""}`;
            return (
              <Pressable
                accessibilityHint="Shows what you can do with it"
                accessibilityLabel={`${waiting.track.name}, ${second}, ${when ?? "not yet"}, ${votes(waiting.score)}`}
                accessibilityRole="button"
                onPress={() => setOpened(waiting.track.id)}
                style={({ pressed }) => [styles.row, pressed && styles.pressed]}
              >
                <Cover size={56} uri={waiting.track.image} />
                <View style={styles.text}>
                  <Text numberOfLines={2} variant="item">
                    {waiting.track.name}
                  </Text>
                  <Text numberOfLines={1} tone="muted" variant="caption">
                    {second}
                  </Text>
                </View>
                <View style={styles.when}>
                  <Text tone={when === null ? "muted" : "accent"} variant="captionStrong">
                    {when ?? "not yet"}
                  </Text>
                  <Text tone="muted" variant="caption">
                    {votes(waiting.score)}
                  </Text>
                </View>
              </Pressable>
            );
          }}
          showsVerticalScrollIndicator={false}
          style={styles.fill}
        />
      )}

      <TrackSheet
        onClose={() => setOpened(null)}
        onTakeOut={(track) => {
          setOpened(null);
          attempt(() => fissa.takeBack(track));
        }}
        onVote={(track, vote) => attempt(() => fissa.vote(track, vote))}
        place={openedSong?.place ?? 0}
        points={party.points}
        shop={party.shop}
        waiting={openedSong?.waiting ?? null}
      />
    </Screen>
  );
}

function Head() {
  return (
    <View style={styles.head}>
      <IconButton icon="arrow-left" label="Back" onPress={back} size={40} />
      <Title style={styles.fill}>Your songs</Title>
    </View>
  );
}

const styles = StyleSheet.create({
  fill: { flex: 1 },
  head: { flexDirection: "row", alignItems: "center", gap: 8, marginLeft: -8, paddingTop: space.s },
  spots: { gap: 10 },
  extra: { flexDirection: "row", alignItems: "center", gap: 10 },
  spotsHead: { flexDirection: "row", alignItems: "baseline", justifyContent: "space-between", gap: 12 },
  list: { gap: 4, paddingTop: space.s, paddingBottom: space.l },
  row: { flexDirection: "row", alignItems: "center", gap: 12, minHeight: 72, paddingVertical: 8 },
  text: { flex: 1, gap: 4 },
  when: { alignItems: "flex-end", gap: 4 },
  pressed: { opacity: 0.7 },
});
