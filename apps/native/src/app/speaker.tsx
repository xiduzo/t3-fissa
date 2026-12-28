import { useLocalSearchParams } from "expo-router";
import * as fissa from "fissa-node";
import { useEffect, useRef, useState } from "react";
import { Linking, StyleSheet, View } from "react-native";

import { Banner } from "@/components/Banner";
import { Button } from "@/components/Button";
import { EmptyState } from "@/components/EmptyState";
import { Icon } from "@/components/Icon";
import { IconButton } from "@/components/IconButton";
import { Screen } from "@/components/Screen";
import { Skeleton } from "@/components/Skeleton";
import { Busy } from "@/components/start/Busy";
import { Column } from "@/components/start/Column";
import { CloseButton } from "@/components/CloseButton";
import { goBack, toParty } from "@/components/start/navigate";
import { SpeakerChoice } from "@/components/start/SpeakerChoice";
import { roomName, short } from "@/components/start/words";
import { Text, Title } from "@/components/Text";
import { act, reason, useParty } from "@/lib/party";
import { playOn, signIn } from "@/lib/spotify";
import { space, useColors } from "@/lib/theme";

/**
 * Where the music plays. From home it starts a fissa on the chosen speaker,
 * with the songs of `playlist` when one was picked. From a running fissa
 * (no `playlist`) it only moves the music to another speaker.
 */
export default function SpeakerScreen() {
  const party = useParty();
  const { playlist, name } = useLocalSearchParams<{
    playlist?: string;
    name?: string;
  }>();
  if (party === null) {
    return <Busy label="Starting Fissa" />;
  }
  return (
    <Speakers
      party={party}
      playlist={playlist === "" ? undefined : playlist}
      playlistName={name}
    />
  );
}

type Found =
  | { state: "loading" }
  | { state: "ready"; list: fissa.Speaker[] }
  | { state: "failed"; why: string };

interface Props {
  party: fissa.View;
  playlist: string | undefined;
  playlistName: string | undefined;
}

function Speakers({ party, playlist, playlistName }: Props) {
  const color = useColors();
  const [found, setFound] = useState<Found>({ state: "loading" });
  const [chosen, setChosen] = useState<string | null>(null);
  /** Null until Spotify said whether the account is Premium. */
  const [premium, setPremium] = useState<boolean | null>(null);
  const [attempt, setAttempt] = useState(0);
  const [busy, setBusy] = useState<"start" | "spotify" | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  /** The playlist's songs are in the queue: a second try must not add them again. */
  const added = useRef(false);
  const signedIn = party.signedIn;
  const changing = playlist === undefined && party.invite !== null;

  useEffect(() => {
    if (!signedIn) {
      return;
    }
    let live = true;
    setFound({ state: "loading" });
    fissa.speakers().then(
      (list) => {
        if (!live) return;
        setFound({ state: "ready", list });
        setChosen((choice) => {
          if (
            list.some((speaker) => speaker.id !== null && speaker.id === choice)
          ) {
            return choice;
          }
          const first =
            list.find((speaker) => speaker.id !== null && speaker.isActive) ??
            list.find((speaker) => speaker.id !== null);
          return first?.id ?? null;
        });
      },
      (error: unknown) => {
        if (live) setFound({ state: "failed", why: reason(error) });
      },
    );
    fissa.account().then(
      (account) => {
        if (live) setPremium(account.premium);
      },
      // Unknown: the note about Premium stays, and Spotify says so on play.
      () => undefined,
    );
    return () => {
      live = false;
    };
  }, [signedIn, attempt]);

  const list = found.state === "ready" ? found.list : [];
  const speaker =
    list.find((one) => one.id !== null && one.id === chosen) ?? null;
  const lookAgain = () => setAttempt((count) => count + 1);

  const go = async () => {
    if (speaker?.id == null) {
      return;
    }
    setBusy("start");
    setProblem(null);
    try {
      if (changing) {
        await playOn(speaker.id);
        goBack();
        return;
      }
      // After a try that got halfway the fissa exists: go on from there.
      if (party.invite === null) {
        await act(() => fissa.host(roomName(party)));
      }
      await playOn(speaker.id);
      if (playlist !== undefined && !added.current) {
        await act(() => fissa.addPlaylist(playlist));
        added.current = true;
      }
      toParty();
    } catch (error) {
      setProblem(reason(error));
    } finally {
      setBusy(null);
    }
  };

  const connect = async () => {
    setBusy("spotify");
    setProblem(null);
    try {
      await signIn(true);
    } catch (error) {
      setProblem(reason(error));
    } finally {
      setBusy(null);
    }
  };

  const openSpotify = () => {
    Linking.openURL("spotify://").catch(() =>
      Linking.openURL("https://open.spotify.com").catch(() => undefined),
    );
  };

  const header = (
    <View style={styles.top}>
      <CloseButton onPress={goBack} />
      {signedIn && (
        <IconButton
          disabled={found.state === "loading" || busy !== null}
          icon="refresh-cw"
          label="Look for speakers again"
          onPress={lookAgain}
        />
      )}
    </View>
  );

  if (!signedIn) {
    return (
      <Screen headed>
        <Column fill gap={space.m}>
          {header}
          <EmptyState
            action={{
              title: "Connect Spotify",
              icon: "music",
              onPress: () => void connect(),
            }}
            body={
              problem ??
              "The speaker plays from your Spotify account. It needs Spotify Premium."
            }
            icon={problem === null ? "speaker" : "alert-circle"}
            title={
              problem === null
                ? "Connect Spotify to play"
                : "Spotify didn't connect"
            }
            tone={problem === null ? "accent" : "problem"}
          />
        </Column>
      </Screen>
    );
  }

  const title =
    speaker === null
      ? "Choose a speaker"
      : `${changing ? "Play" : "Start"} on ${short(speaker.name, 20)}`;

  return (
    <Screen headed
      scroll
      footer={
        <Column>
          <Button
            busy={busy === "start"}
            disabled={speaker === null || premium === false || busy !== null}
            title={title}
            onPress={() => void go()}
          />
        </Column>
      }
    >
      <Column>
        {header}
        <View style={styles.head}>
          <Title>Where should the music play?</Title>
          {!changing &&
            playlist !== undefined &&
            playlistName !== undefined &&
            playlistName !== "" && (
              <Text tone="muted">Starting from {playlistName}.</Text>
            )}
        </View>

        {found.state === "loading" ? (
          <View
            accessibilityLabel="Looking for speakers"
            accessible
            style={styles.loading}
          >
            {[0, 1, 2].map((at) => (
              <View key={at} style={styles.ghost}>
                <Skeleton width={24} height={24} radius={6} />
                <View style={styles.lines}>
                  <Skeleton width="55%" height={14} />
                  <Skeleton width="35%" height={10} />
                </View>
              </View>
            ))}
          </View>
        ) : found.state === "failed" ? (
          <EmptyState
            action={{
              title: "Try again",
              icon: "refresh-cw",
              onPress: lookAgain,
            }}
            body={found.why}
            boxed
            icon="alert-circle"
            title="Spotify didn't answer"
            tone="problem"
          />
        ) : list.length === 0 ? (
          <EmptyState
            action={{
              title: "Look again",
              icon: "refresh-cw",
              onPress: lookAgain,
            }}
            body="Open Spotify on the phone, computer or speaker that should play. Then look again."
            boxed
            icon="speaker"
            secondary={{
              title: "Open Spotify",
              icon: "external-link",
              onPress: openSpotify,
            }}
            title="No speakers found"
          />
        ) : (
          <View accessibilityRole="radiogroup">
            {list.map((one, at) => (
              <SpeakerChoice
                disabled={busy !== null}
                key={one.id ?? `${one.name}-${at}`}
                selected={one.id !== null && one.id === chosen}
                speaker={one}
                onPress={() => setChosen(one.id)}
              />
            ))}
          </View>
        )}

        {premium === false ? (
          <Banner
            body="Spotify only plays a fissa's music from a Premium account. You can still join a fissa, vote and add songs."
            icon="alert-circle"
            kind="problem"
            title="This Spotify account isn't Premium"
          />
        ) : (
          <View style={styles.note}>
            <Icon name="info" size={16} color={color.warning} />
            <Text variant="small" style={styles.noteText}>
              Playing music needs Spotify Premium. Joining doesn't.
            </Text>
          </View>
        )}

        {problem !== null && (
          <Banner
            body={problem}
            icon="alert-circle"
            kind="problem"
            title={
              changing
                ? "The music didn't move"
                : party.invite === null
                  ? "The fissa didn't start"
                  : "The music didn't start"
            }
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
    justifyContent: "flex-end",
    marginHorizontal: -space.s,
  },
  head: { gap: space.s },
  loading: { gap: space.l, paddingVertical: 12 },
  ghost: { flexDirection: "row", alignItems: "center", gap: 12 },
  lines: { flex: 1, gap: space.s },
  note: { flexDirection: "row", alignItems: "flex-start", gap: space.s },
  noteText: { flex: 1 },
});
