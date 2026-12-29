import { Redirect, router } from "expo-router";
import * as fissa from "fissa-node";
import { useState } from "react";
import { FlatList, StyleSheet, View } from "react-native";

import { Banner } from "@/components/Banner";
import { Button } from "@/components/Button";
import { EmptyState } from "@/components/EmptyState";
import { SongRowsLoading } from "@/components/party/SongRow";
import { TrackSheet } from "@/components/party/TrackSheet";
import { refusal, songs } from "@/components/party/words";
import { YourSong } from "@/components/party/YourSong";
import { isPending, offerProblem, points as count, spendRefusal } from "@/components/points/words";
import { ProgressBar } from "@/components/ProgressBar";
import { Screen } from "@/components/Screen";
import { SpotifyLink } from "@/components/SpotifyLink";
import { Text, Title } from "@/components/Text";
import { timeOfDay, until, useNow } from "@/lib/format";
import { act, useParty } from "@/lib/party";
import { space } from "@/lib/theme";

const HOUR_MS = 60 * 60_000;
/** More spots than this are drawn as one bar instead of a piece each. */
const MOST_PIECES = 10;

/** "Your songs": the member's spots this hour and when each of their songs plays. */
export default function Songs() {
  const party = useParty();
  const now = useNow(15_000);
  const [opened, setOpened] = useState<string | null>(null);
  const [problem, setProblem] = useState<string | null>(null);

  if (party === null) {
    return (
      <Screen headed gap={space.m}>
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
    <Screen headed footer={footer} gap={space.m}>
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
          // The covers and titles are Spotify's: its logo and link stand above them.
          ListHeaderComponent={
            <View style={styles.spotify}>
              <SpotifyLink />
            </View>
          }
          renderItem={({ item: { waiting, place } }) => (
            <YourSong
              onPress={() => setOpened(waiting.track.id)}
              place={place}
              waiting={waiting}
              when={plays(waiting, place)}
            />
          )}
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
  return <Title>Your songs</Title>;
}

const styles = StyleSheet.create({
  fill: { flex: 1 },
  spots: { gap: 10 },
  extra: { flexDirection: "row", alignItems: "center", gap: 10 },
  spotsHead: { flexDirection: "row", alignItems: "baseline", justifyContent: "space-between", gap: 12 },
  list: { gap: 4, paddingTop: space.s, paddingBottom: space.l },
  spotify: { paddingVertical: space.s },
});
