import { Redirect, router } from "expo-router";
import * as fissa from "fissa-node";
import { useState } from "react";
import { FlatList, ScrollView, StyleSheet, View } from "react-native";

import { Banner } from "@/components/Banner";
import { Button } from "@/components/Button";
import { EmptyState } from "@/components/EmptyState";
import { NextRace } from "@/components/party/NextRace";
import { PartyHeader } from "@/components/party/PartyHeader";
import { PartyNews } from "@/components/party/PartyNews";
import { Stage } from "@/components/party/Stage";
import { TrackSheet } from "@/components/party/TrackSheet";
import { useVotedOut, VotedOutSheet } from "@/components/party/VotedOutSheet";
import { refusal } from "@/components/party/words";
import { DuelResult, useDuelResult } from "@/components/points/DuelResult";
import { DuelStage } from "@/components/points/DuelStage";
import { SpendNews, useNewSpend } from "@/components/points/SpendNews";
import { duelComing, spendRefusal } from "@/components/points/words";
import { QueueRow } from "@/components/QueueRow";
import { Screen } from "@/components/Screen";
import { Skeleton } from "@/components/Skeleton";
import { SpotifyLink } from "@/components/SpotifyLink";
import { Text } from "@/components/Text";
import { personName, queueLength, until, useNow } from "@/lib/format";
import { act, useParty } from "@/lib/party";
import { playHere, signIn } from "@/lib/spotify";
import { radius, space, useWide } from "@/lib/theme";

const NO_SONGS_OUT: readonly fissa.VotedOut[] = [];
/** How long a sheet takes to fade away. */
const SHEET_CLOSES_MS = 350;

/** The Queue tab: what plays, what comes next, and the votes. */
export default function Party() {
  const party = useParty();
  // On a tablet the queue stands beside what plays.
  const wide = useWide();
  // For "in about 5 min" and for news that expires: no need to tick each second.
  const now = useNow(15_000);
  const [problem, setProblem] = useState<string | null>(null);
  const [opened, setOpened] = useState<string | null>(null);
  const { next: out, dismiss } = useVotedOut(party?.votedOut ?? NO_SONGS_OUT, now);
  const [pickProblem, setPickProblem] = useState<string | null>(null);
  const decided = useDuelResult(party?.duels ?? null);
  const spent = useNewSpend(party?.shop.spends ?? null, now);

  if (party === null) {
    return <Loading />;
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
  const cast = (track: string, vote: fissa.Vote) => attempt(() => fissa.vote(track, vote));
  const add = () => router.navigate("/add");
  const pick = (duel: string, track: string) => {
    setPickProblem(null);
    act(() => fissa.duelVote(duel, track)).catch((error: unknown) => setPickProblem(spendRefusal(error)));
  };

  const playing = party.nowPlaying;
  const queue = party.queue;
  const openedAt = opened === null ? -1 : queue.findIndex((waiting) => waiting.track.id === opened);
  const openedSong = queue[openedAt] ?? null;
  const duel = party.duels.open;
  const coming = party.duels.coming === null ? null : duelComing(party.duels.coming, playing !== null);
  // The card of what plays carries Spotify's logo and link. When it is not
  // on the screen, the queue carries them.
  const credited = playing !== null && party.playerStopped === null && duel === null && decided === null;

  const news = (
    <>
      {problem !== null && (
        <Banner
          action={{ title: "OK", onPress: () => setProblem(null) }}
          icon="alert-circle"
          kind="problem"
          title={problem}
        />
      )}
      <PartyNews now={now} party={party} />
      {spent !== null && duel === null && <SpendNews spend={spent} />}
      {coming !== null && duel === null && decided === null && (
        <Banner icon="zap" kind="strip" note={coming.note === "" ? undefined : coming.note} title={coming.title} />
      )}
    </>
  );

  // A duel takes the place of what plays, and so does its result for a moment.
  const stage =
    duel !== null ? (
      <DuelStage duel={duel} height={wide ? 200 : 176} onPick={(track) => pick(duel.id, track)} problem={pickProblem} />
    ) : decided !== null ? (
      <DuelResult cover={wide ? 200 : 148} duel={decided} streak={party.duels.streak} />
    ) : (
      <>
        <Stage
          cover={wide ? 260 : 104}
          layout={wide ? "stack" : "card"}
          onAdd={add}
          onPlaylists={() => router.navigate({ pathname: "/add", params: { show: "playlists" } })}
          onRetry={() => attempt(playHere)}
          onSignIn={() => attempt(() => signIn(true))}
          onSpeaker={() => router.push("/speaker")}
          party={party}
        />
        {party.isHost && playing !== null && party.playerStopped === null && (
          <View style={styles.skip}>
            <Button
              icon="skip-forward"
              kind="quiet"
              label={`Skip ${playing.track.name}`}
              onPress={() => attempt(fissa.skip)}
              size="small"
              title="Skip this song"
            />
          </View>
        )}
        <NextRace onVote={cast} playing={playing} queue={queue} />
      </>
    );

  // With nothing playing and nothing waiting, the stage already says so.
  const upNext = (playing !== null || queue.length > 0) && (
    <View style={styles.upNext}>
      <Text accessibilityRole="header" variant="heading">
        Up next
      </Text>
      {queue.length > 0 && (
        <Text tone="muted" variant="caption">
          {queueLength(queue)}
        </Text>
      )}
    </View>
  );

  const list = (
    <FlatList
      contentContainerStyle={styles.list}
      // The header above the list hides it from the tab bar's own inset, so ask for it here.
      contentInsetAdjustmentBehavior="automatic"
      data={queue}
      keyExtractor={(waiting) => waiting.track.id}
      ListEmptyComponent={
        playing === null ? undefined : (
          <EmptyState
            action={party.ending === null ? { title: "Add a song", onPress: add, icon: "plus" } : undefined}
            body={
              party.ending === null
                ? "Nothing waits after this song. Add the next one."
                : "Nothing waits after this song. The fissa is wrapping up."
            }
            boxed
            icon="music"
            title="The queue is empty"
          />
        )
      }
      ListHeaderComponent={
        <View style={styles.top}>
          {news}
          {!wide && stage}
          {upNext}
          {queue.length > 0 && !credited && <SpotifyLink />}
        </View>
      }
      renderItem={({ item, index }) => (
        <QueueRow
          addedByName={personName(item.addedByName)}
          hint={
            item.addedByMe && playing !== null
              ? index === 0
                ? "yours · up next"
                : `yours · ${until(item.startsAtMs, now)}`
              : undefined
          }
          onLongPress={() => setOpened(item.track.id)}
          onPress={() => (item.addedByMe ? router.push("/songs") : setOpened(item.track.id))}
          onVote={(vote) => cast(item.track.id, vote)}
          waiting={item}
        />
      )}
      showsVerticalScrollIndicator={false}
      style={styles.fill}
    />
  );

  return (
    <Screen gap={space.m} tabbed wide={wide}>
      <PartyHeader onPeople={() => router.push("/people")} onPoints={() => router.push("/points")} party={party} />
      {wide ? (
        <View style={styles.columns}>
          <ScrollView
            contentContainerStyle={styles.side}
            contentInsetAdjustmentBehavior="automatic"
            showsVerticalScrollIndicator={false}
            style={styles.sideWidth}
          >
            {stage}
          </ScrollView>
          {list}
        </View>
      ) : (
        list
      )}

      <TrackSheet
        onClose={() => setOpened(null)}
        onTakeOut={
          openedSong !== null && (openedSong.addedByMe || party.isHost)
            ? (track) => {
                setOpened(null);
                attempt(() => fissa.takeBack(track));
              }
            : undefined
        }
        onVote={cast}
        onYourSongs={
          openedSong?.addedByMe === true
            ? () => {
                setOpened(null);
                router.push("/songs");
              }
            : undefined
        }
        place={openedAt + 1}
        points={party.points}
        shop={party.shop}
        waiting={openedSong}
      />
      <VotedOutSheet
        onClose={() => out !== null && dismiss(out.id)}
        onFind={() => {
          if (out !== null) {
            dismiss(out.id);
          }
          // The sheet closes first: a tab that changes under it would leave it open.
          setTimeout(add, SHEET_CLOSES_MS);
        }}
        out={openedSong === null ? out : null}
        queued={queue.map((waiting) => waiting.track.id)}
        signedIn={party.signedIn}
      />
    </Screen>
  );
}

/** The shape of the screen while the node starts. */
function Loading() {
  return (
    <Screen gap={space.m} tabbed>
      <View accessibilityLabel="Loading the fissa" accessibilityRole="progressbar" accessible style={styles.top}>
        <Skeleton height={28} width="55%" />
        <Skeleton height={132} radius={radius.xxl} />
        <Skeleton height={20} width="30%" />
        {Array.from({ length: 4 }, (_, at) => (
          <Skeleton height={56} key={at} radius={radius.l} />
        ))}
      </View>
    </Screen>
  );
}

const styles = StyleSheet.create({
  fill: { flex: 1 },
  columns: { flex: 1, flexDirection: "row", gap: space.xl },
  sideWidth: { flexGrow: 0, width: 320 },
  side: { gap: space.m, paddingBottom: space.l },
  top: { gap: space.m, paddingBottom: space.s },
  list: { gap: 4, paddingBottom: space.l },
  skip: { flexDirection: "row", justifyContent: "flex-end" },
  upNext: {
    flexDirection: "row",
    alignItems: "baseline",
    justifyContent: "space-between",
    gap: 12,
    paddingTop: space.s,
  },
});
