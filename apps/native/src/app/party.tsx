import { Redirect, router } from "expo-router";
import * as fissa from "fissa-node";
import { useState } from "react";
import { FlatList, StyleSheet, Text, useWindowDimensions, View } from "react-native";
import { SafeAreaView } from "react-native-safe-area-context";

import { Button } from "@/components/Button";
import { NowPlaying } from "@/components/NowPlaying";
import { QueueRow } from "@/components/QueueRow";
import { act, reason, useParty } from "@/lib/party";
import { playHere } from "@/lib/spotify";
import { type Colors, space, useStyles, WIDE } from "@/lib/theme";

export default function Party() {
  const party = useParty();
  const styles = useStyles(themed);
  const { width } = useWindowDimensions();
  const [problem, setProblem] = useState<string | null>(null);

  if (party === null || party.invite === null) {
    return <Redirect href="/" />;
  }

  const attempt = (action: () => Promise<unknown>) => {
    setProblem(null);
    act(action).catch((error: unknown) => setProblem(reason(error)));
  };

  const wide = width >= WIDE;

  const playing = (
    <View style={[styles.playing, wide && styles.playingWide]}>
      <NowPlaying
        playing={party.nowPlaying}
        waiting={party.queue.length}
        cover={wide ? 300 : 200}
      />
      {party.isHost && party.nowPlaying !== null && (
        <Button title="Skip" kind="quiet" onPress={() => attempt(fissa.skip)} />
      )}
      <Music party={party} attempt={attempt} />
      {problem !== null && <Text style={styles.problem}>{problem}</Text>}
    </View>
  );

  const header = (
    <View style={styles.header}>
      <Text accessibilityRole="header" style={styles.heading}>
        Up next
      </Text>
      <Text style={styles.points}>{party.points} points</Text>
    </View>
  );

  const queue = (
    <FlatList
      contentContainerStyle={styles.queue}
      data={party.queue}
      keyExtractor={(waiting) => waiting.track.id}
      ListEmptyComponent={<Text style={styles.empty}>No tracks yet 🎶 Add something good.</Text>}
      ListHeaderComponent={
        wide ? (
          header
        ) : (
          <>
            {playing}
            {header}
          </>
        )
      }
      renderItem={({ item }) => (
        <QueueRow
          waiting={item}
          onVote={(vote) => attempt(() => fissa.vote(item.track.id, vote))}
        />
      )}
      style={styles.fill}
    />
  );

  return (
    <SafeAreaView edges={["top", "left", "right"]} style={styles.screen}>
      <View style={styles.bar}>
        <Button title="Leave" kind="quiet" onPress={() => attempt(fissa.leave)} />
        <Button title="Invite" kind="quiet" onPress={() => router.push("/invite")} />
      </View>
      {wide ? (
        <View style={styles.columns}>
          {playing}
          {queue}
        </View>
      ) : (
        queue
      )}
      <SafeAreaView edges={["bottom"]} style={styles.footer}>
        <Button title="Add tracks" onPress={() => router.push("/search")} />
      </SafeAreaView>
    </SafeAreaView>
  );
}

/** Says who plays the music, and what to do when nobody does. */
function Music({
  party,
  attempt,
}: {
  party: fissa.View;
  attempt: (action: () => Promise<unknown>) => void;
}) {
  const styles = useStyles(themed);
  if (party.playerStopped !== null) {
    return (
      <View style={styles.notice}>
        <Text style={styles.noticeText}>This device stopped playing: {party.playerStopped}.</Text>
        <Button
          title="Try again"
          kind="quiet"
          onPress={() => attempt(playHere)}
        />
      </View>
    );
  }
  if (party.iAmThePlayer) {
    return <Text style={styles.status}>Your Spotify plays the music.</Text>;
  }
  if (party.player !== null) {
    return <Text style={styles.status}>Another device plays the music.</Text>;
  }
  if (party.mayPlay) {
    return <Text style={styles.status}>Your Spotify plays as soon as there is a track.</Text>;
  }
  return (
    <View style={styles.notice}>
      <Text style={styles.noticeText}>
        No device plays the music yet. This one can, with Spotify Premium.
      </Text>
      <Button title="Play from this device" kind="quiet" onPress={() => attempt(playHere)} />
    </View>
  );
}

const themed = (color: Colors) =>
  StyleSheet.create({
    screen: { flex: 1, backgroundColor: color.background },
    fill: { flex: 1 },
    bar: {
      flexDirection: "row",
      justifyContent: "space-between",
      paddingHorizontal: space.m,
      paddingVertical: space.s,
    },
    columns: { flex: 1, flexDirection: "row" },
    playing: { gap: space.m, paddingVertical: space.m },
    playingWide: { width: 400, paddingHorizontal: space.l },
    queue: {
      paddingHorizontal: space.m,
      paddingBottom: space.l,
      width: "100%",
      maxWidth: 720,
      alignSelf: "center",
    },
    header: {
      flexDirection: "row",
      alignItems: "baseline",
      justifyContent: "space-between",
      paddingTop: space.m,
      paddingBottom: space.s,
    },
    heading: { color: color.text, fontSize: 20, fontWeight: "700" },
    points: { color: color.muted, fontSize: 15, fontVariant: ["tabular-nums"] },
    empty: { color: color.muted, fontSize: 16, paddingVertical: space.l },
    status: { color: color.muted, fontSize: 14, textAlign: "center" },
    notice: {
      gap: space.s,
      padding: space.m,
      borderRadius: 14,
      backgroundColor: color.surface,
      borderColor: color.line,
      borderWidth: 1,
    },
    noticeText: { color: color.text, fontSize: 15, lineHeight: 22 },
    problem: { color: color.problem, fontSize: 15, lineHeight: 22, textAlign: "center" },
    footer: {
      paddingHorizontal: space.m,
      paddingTop: space.s,
      paddingBottom: space.s,
      borderTopColor: color.line,
      borderTopWidth: StyleSheet.hairlineWidth,
      width: "100%",
      maxWidth: 720,
      alignSelf: "center",
    },
  });
