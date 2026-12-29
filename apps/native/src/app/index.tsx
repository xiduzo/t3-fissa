import { type Href, Redirect, router } from "expo-router";
import * as fissa from "fissa-node";
import { useEffect, useState } from "react";
import { StyleSheet, View } from "react-native";

import { Banner } from "@/components/Banner";
import { Button } from "@/components/Button";
import { Card } from "@/components/Card";
import { EmptyState } from "@/components/EmptyState";
import { IconButton } from "@/components/IconButton";
import { Screen } from "@/components/Screen";
import { Busy } from "@/components/start/Busy";
import { Column } from "@/components/start/Column";
import { NearbyCard } from "@/components/start/NearbyCard";
import { PlaylistPicker, SURPRISE } from "@/components/start/PlaylistPicker";
import { Rings } from "@/components/start/Rings";
import { useWelcomed } from "@/components/start/welcomed";
import { firstName, short } from "@/components/start/words";
import { Text, Title } from "@/components/Text";
import { reason, startNode, useParty } from "@/lib/party";
import { signIn } from "@/lib/spotify";
import { font, space } from "@/lib/theme";

/** Home: the fissas in the room, and a way to start one. */
/**
 * A screen to open at launch while developing, where a simulator cannot be
 * tapped: `EXPO_PUBLIC_OPEN=/gallery bunx expo start`.
 */
const open = __DEV__ ? process.env.EXPO_PUBLIC_OPEN : undefined;
/**
 * A name to go by on such a launch, so that a simulator joins a fissa without
 * a keyboard: `EXPO_PUBLIC_AS=Sim EXPO_PUBLIC_OPEN=/join?invite=…`.
 */
const as = __DEV__ ? (process.env.EXPO_PUBLIC_AS ?? "") : "";
/** `EXPO_PUBLIC_LEAVE=1` leaves the fissa the device is in first, so that it can join another. */
const leaveFirst = __DEV__ && process.env.EXPO_PUBLIC_LEAVE === "1";
let opened = false;

export default function Start() {
  const [named, setNamed] = useState(as === "");
  useEffect(() => {
    if (named) return;
    void startNode()
      .then(() => (fissa.view().profile === null ? fissa.setProfile(as) : null))
      .then(() => (leaveFirst && fissa.view().invite !== null ? fissa.leave(true) : null))
      .catch(() => null)
      .then(() => setNamed(true));
  }, [named]);
  if (!named) {
    return null;
  }
  if (open !== undefined && open !== "" && !opened) {
    opened = true;
    return <Redirect href={open as Href} />;
  }
  return <Home />;
}

function Home() {
  const party = useParty();
  const welcomed = useWelcomed();
  const [problem, setProblem] = useState<string | null>(null);
  const [attempt, setAttempt] = useState(0);

  useEffect(() => {
    let live = true;
    startNode().then(
      () => {
        if (live) setProblem(null);
      },
      (error: unknown) => {
        if (live) setProblem(reason(error));
      },
    );
    return () => {
      live = false;
    };
  }, [attempt]);

  if (party === null) {
    if (problem === null) {
      return <Busy label="Starting Fissa" />;
    }
    return (
      <Screen>
        <Column fill>
          <EmptyState
            action={{
              title: "Try again",
              icon: "refresh-cw",
              onPress: () => {
                setProblem(null);
                setAttempt((count) => count + 1);
              },
            }}
            body={problem}
            icon="alert-triangle"
            title="Fissa couldn't start"
            tone="problem"
          />
        </Column>
      </Screen>
    );
  }
  if (party.invite !== null) {
    return <Redirect href="/party" />;
  }
  if (welcomed === null) {
    return <Busy label="Starting Fissa" />;
  }
  if (!welcomed) {
    return <Redirect href="/welcome" />;
  }
  return <Lobby party={party} />;
}

type Playlists =
  | { state: "loading" }
  | { state: "ready"; list: fissa.Playlist[] }
  | { state: "failed"; why: string };

function Lobby({ party }: { party: fissa.View }) {
  const [playlists, setPlaylists] = useState<Playlists>({ state: "loading" });
  /** A playlist's id, `SURPRISE`, or null for a fissa that starts empty. */
  const [chosen, setChosen] = useState<string | null>(null);
  const [attempt, setAttempt] = useState(0);
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  const signedIn = party.signedIn;
  const nearby = party.nearby;
  const name = firstName(party.profile?.name ?? "");

  useEffect(() => {
    if (!signedIn) {
      return;
    }
    let live = true;
    setPlaylists({ state: "loading" });
    fissa.playlists().then(
      (found) => {
        if (!live) return;
        const list = found.filter((playlist) => playlist.tracks > 0);
        setPlaylists({ state: "ready", list });
        setChosen((choice) => choice ?? list[0]?.id ?? null);
      },
      (error: unknown) => {
        if (live) setPlaylists({ state: "failed", why: reason(error) });
      },
    );
    return () => {
      live = false;
    };
  }, [signedIn, attempt]);

  const list = signedIn && playlists.state === "ready" ? playlists.list : [];
  const picked =
    chosen === SURPRISE
      ? null
      : (list.find((playlist) => playlist.id === chosen) ?? null);
  const surprise = chosen === SURPRISE && list.length > 0;

  const start = async () => {
    setProblem(null);
    if (!signedIn) {
      // The speaker plays from the starter's Spotify. Their playlists show up
      // here once they are signed in.
      setBusy(true);
      try {
        await signIn(true);
      } catch (error) {
        setProblem(reason(error));
      } finally {
        setBusy(false);
      }
      return;
    }
    const from = surprise
      ? list[Math.floor(Math.random() * list.length)]
      : picked;
    if (from === undefined || from === null) {
      router.push("/speaker");
    } else {
      router.push({
        pathname: "/speaker",
        params: { playlist: from.id, name: from.name },
      });
    }
  };

  const title = surprise
    ? "Start with a surprise"
    : picked !== null
      ? `Start with ${short(picked.name, 18)}`
      : "Start your own fissa";

  return (
    <Screen
      scroll
      footer={
        <Column>
          <Button
            busy={busy}
            icon={surprise || picked !== null ? undefined : "plus"}
            // One loud thing per screen: with a fissa in the room, joining it is.
            kind={
              nearby.some((found) => found.protocol === "same")
                ? "outline"
                : "primary"
            }
            title={title}
            onPress={() => void start()}
          />
        </Column>
      }
    >
      <Column>
        <View style={styles.top}>
          <Title numberOfLines={1} style={styles.hey}>
            {name === "" ? "Hey there" : `Hey ${name}`}
          </Title>
          <IconButton
            icon="user"
            label="Your name and Spotify"
            size={40}
            onPress={() => router.push("/name")}
          />
        </View>

        {nearby.length > 0 ? (
          nearby.map((found) => (
            <NearbyCard
              fissa={found}
              key={found.invite}
              onJoin={() =>
                router.push({
                  pathname: "/join",
                  params: { invite: found.invite },
                })
              }
            />
          ))
        ) : (
          <Card
            kind="dashed"
            padding={space.l}
            gap={space.m}
            style={styles.nobody}
          >
            <Rings />
            <View style={styles.words}>
              <Text center variant="subhead">
                No fissas in this room yet
              </Text>
              <Text center variant="small" tone="muted">
                When someone here starts one, you'll see it.
              </Text>
            </View>
          </Card>
        )}

        <View style={styles.code}>
          <Button
            kind="ghost"
            size="small"
            title="Have an invite code?"
            onPress={() => router.push("/join")}
          />
        </View>

        <View style={styles.own}>
          <Text
            accessibilityRole="header"
            variant="heading"
            style={styles.light}
          >
            {nearby.length > 0 ? "Or start your own" : "Start your own"}
          </Text>
          {!signedIn ? (
            <Text variant="small" tone="muted">
              You connect Spotify first, then pick a playlist to start from. The
              speaker needs Spotify Premium.
            </Text>
          ) : playlists.state === "failed" ? (
            <Banner
              action={{
                title: "Try again",
                onPress: () => setAttempt((count) => count + 1),
              }}
              body={`You can still start with an empty queue. ${playlists.why}`}
              icon="alert-circle"
              kind="problem"
              title="Your playlists didn't load"
            />
          ) : playlists.state === "ready" && list.length === 0 ? (
            <Text variant="small" tone="muted">
              No playlists with songs on your Spotify. Start with an empty queue
              and add songs by search.
            </Text>
          ) : (
            <>
              <PlaylistPicker
                chosen={chosen}
                playlists={playlists.state === "ready" ? list : null}
                onChoose={setChosen}
              />
              {playlists.state === "ready" && chosen === null && (
                <Text variant="small" tone="muted">
                  No playlist picked: the queue starts empty.
                </Text>
              )}
            </>
          )}
        </View>

        {problem !== null && (
          <Banner
            body={problem}
            icon="alert-circle"
            kind="problem"
            title="Spotify didn't connect"
          />
        )}
      </Column>
    </Screen>
  );
}

const styles = StyleSheet.create({
  top: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    gap: space.m,
    marginTop: space.s,
  },
  hey: { flex: 1 },
  nobody: { alignItems: "center" },
  words: { gap: space.s, alignSelf: "stretch" },
  // A small button keeps to the start of a column: a row puts it in the middle.
  code: { flexDirection: "row", justifyContent: "center", marginTop: -space.s },
  own: { gap: 12 },
  light: { fontFamily: font.regular },
});
