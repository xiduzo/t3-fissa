import { Redirect, router, useLocalSearchParams } from "expo-router";
import * as fissa from "fissa-node";
import { useEffect, useState } from "react";
import { StyleSheet, View } from "react-native";

import { Banner } from "@/components/Banner";
import { Button } from "@/components/Button";
import { EmptyState } from "@/components/EmptyState";
import { Screen } from "@/components/Screen";
import { Skeleton } from "@/components/Skeleton";
import { Column } from "@/components/start/Column";
import { Field } from "@/components/start/Field";
import { goBack, toParty } from "@/components/start/navigate";
import { SongChoice } from "@/components/start/SongChoice";
import { SpotifyLink } from "@/components/SpotifyLink";
import { type Step, Steps } from "@/components/start/Steps";
import {
  inviteFrom,
  inviteIn,
  nearbyName,
  otherVersion,
  short,
} from "@/components/start/words";
import { Text, Title } from "@/components/Text";
import { partyName } from "@/lib/format";
import { act, look, reason, startNode, useParty } from "@/lib/party";
import { useScanner } from "@/lib/scan";
import { radius, space, useColors } from "@/lib/theme";

/** After this long without the room's queue, the screen says what may be wrong. */
const SLOW_MS = 12_000;

/**
 * Joins a fissa. `/join?invite=…` is where a fissa on the home screen and an
 * invite link (`com.fissa://join?invite=…`) lead. Without an invite the member
 * pastes one.
 */
export default function Join() {
  const { invite, at } = useLocalSearchParams<{ invite?: string; at?: string }>();
  if (invite === undefined || invite === "") {
    return <PasteInvite />;
  }
  return <Joining at={at} invite={invite} key={invite} />;
}

function PasteInvite() {
  const [text, setText] = useState("");
  const invite = inviteFrom(text);
  const [stranger, setStranger] = useState(false);
  const open = (found: string) =>
    router.replace({ pathname: "/join", params: { invite: found } });
  const join = () => {
    if (invite !== "") {
      open(invite);
    }
  };
  const scanner = useScanner((scanned) => {
    const found = inviteIn(scanned);
    if (found === null) {
      setStranger(true);
    } else {
      open(found);
    }
  });
  const scan = () => {
    setStranger(false);
    scanner.scan().catch(() => undefined);
  };
  return (
    <Screen headed scroll>
      <Column>
        <View style={styles.head}>
          <Title>Got an invite?</Title>
          <Text tone="muted">
            Scan the code on a phone that is in the fissa, or paste the link or
            the code someone shared with you.
          </Text>
        </View>
        <Button icon="qr-code" title="Scan a code" onPress={scan} />
        {stranger && (
          <Banner
            body="Ask someone in the fissa to open Invite people and scan the code there."
            icon="alert-circle"
            kind="problem"
            title="That isn't a Fissa invite"
          />
        )}
        {scanner.problem !== null && (
          <Banner
            body={scanner.problem}
            icon="alert-circle"
            kind="problem"
            title="No scanner"
          />
        )}
        <Field
          label="Invite link or code"
          onChangeText={setText}
          onSubmit={join}
          placeholder="Paste it here"
          returnKeyType="go"
          value={text}
        />
        <Button
          disabled={invite === ""}
          icon="arrow-right"
          kind="quiet"
          title="Join"
          onPress={join}
        />
      </Column>
    </Screen>
  );
}

// One join per invite at a time, however often the screen mounts.
let joining: { invite: string; done: Promise<null> } | undefined;

function joinOnce(invite: string): Promise<null> {
  if (joining?.invite !== invite) {
    const done = act(() => fissa.join(invite)).finally(() => {
      if (joining?.done === done) {
        joining = undefined;
      }
    });
    joining = { invite, done };
  }
  return joining.done;
}

type Stage =
  /** The node is starting, or the join is on its way. */
  | { at: "joining" }
  /** The member is in. `songs` is null until Spotify answered what they could bring. */
  | { at: "joined"; songs: fissa.Track[] | null }
  /** Nobody in the room knows what to call this member yet. */
  | { at: "nameless" }
  /** The member is in another fissa. */
  | { at: "elsewhere" }
  | { at: "failed"; code: string; why: string };

/**
 * Tells the node where the host is, when the link says so (`&at=ip:port`).
 * For networks where devices cannot find each other by themselves.
 */
async function meet(invite: string, at: string | undefined) {
  const host = invite.split("-")[2];
  if (at === undefined || at === "" || host === undefined) return;
  await fissa.know(host, at.split(","));
}

function Joining({ invite, at }: { invite: string; at?: string }) {
  const party = useParty();
  const [stage, setStage] = useState<Stage>({ at: "joining" });
  const [attempt, setAttempt] = useState(0);
  const [slow, setSlow] = useState(false);
  const [leaving, setLeaving] = useState(false);

  useEffect(() => {
    let live = true;
    const run = async () => {
      await startNode();
      const before = fissa.view();
      if (before.invite === invite && joining === undefined) {
        // The member opened the link of the fissa they are in.
        if (live) toParty();
        return;
      }
      if (before.invite !== invite) {
        if (before.invite !== null) {
          if (live) setStage({ at: "elsewhere" });
          return;
        }
        // No name, or one that went with a Spotify sign-out.
        if ((before.profile?.name ?? "") === "" && !before.signedIn) {
          if (live) setStage({ at: "nameless" });
          return;
        }
        await meet(invite, at);
        await joinOnce(invite);
      }
      if (!live) return;
      setStage({ at: "joined", songs: null });
      let songs: fissa.Track[] = [];
      if (fissa.view().signedIn) {
        try {
          songs = await fissa.suggestions();
        } catch {
          // Without suggestions the member goes straight in.
        }
      }
      if (live) setStage({ at: "joined", songs });
    };
    setStage({ at: "joining" });
    setSlow(false);
    run().catch((error: unknown) => {
      if (live) {
        setStage({
          at: "failed",
          code: error instanceof fissa.FissaError ? error.code : "failed",
          why: reason(error),
        });
      }
    });
    return () => {
      live = false;
    };
  }, [invite, attempt]);

  const inIt = party !== null && party.invite === invite;
  /** The room's own state has arrived: it has a host. */
  const loaded = stage.at === "joined" && inIt && party.host !== null;
  const songs =
    stage.at === "joined" && stage.songs !== null && loaded
      ? stage.songs
          .filter((track) => party.rules?.explicit !== false || !track.explicit)
          .slice(0, 4)
      : null;
  const waiting =
    stage.at === "joining" || (stage.at === "joined" && songs === null);
  const nothingToBring = songs !== null && songs.length === 0;

  useEffect(() => {
    if (nothingToBring) {
      toParty();
    }
  }, [nothingToBring]);

  useEffect(() => {
    if (!waiting) {
      return;
    }
    const timer = setTimeout(() => setSlow(true), SLOW_MS);
    return () => clearTimeout(timer);
  }, [waiting, attempt]);

  const again = () => setAttempt((count) => count + 1);

  /** Out of a join that did not finish, and back. */
  const stop = async () => {
    setLeaving(true);
    try {
      if (joining?.invite === invite) {
        // The join is still on its way: leave as soon as it lands.
        void joining.done.then(() => fissa.leave()).then(look, () => undefined);
      } else if (fissa.view().invite === invite) {
        await fissa.leave();
      }
    } catch {
      // Not in it after all.
    }
    look();
    goBack();
  };

  const switchOver = async () => {
    setLeaving(true);
    try {
      await act(() => fissa.leave());
      again();
    } catch (error) {
      setStage({ at: "failed", code: "failed", why: reason(error) });
    } finally {
      setLeaving(false);
    }
  };

  if (stage.at === "nameless") {
    return <Redirect href={{ pathname: "/name", params: { invite } }} />;
  }

  if (stage.at === "elsewhere") {
    return (
      <Screen headed>
        <Column fill>
          <EmptyState
            action={{
              title: "Stay there",
              icon: "arrow-left",
              onPress: toParty,
            }}
            body={`Join another one and you leave ${party === null ? "it" : partyName(party)}. Your songs stay in its queue.`}
            icon="users"
            secondary={{
              title: leaving ? "Leaving" : "Leave and join this one",
              onPress: () => void switchOver(),
            }}
            title="You're in a fissa already"
          />
        </Column>
      </Screen>
    );
  }

  if (stage.at === "failed") {
    // The fissa runs another version of the app. The node says who updates.
    const other =
      stage.code === "party-is-newer"
        ? otherVersion.newer
        : stage.code === "party-is-older"
          ? otherVersion.older
          : null;
    // Trying again does not help with an invite that will not work.
    const badInvite = stage.code === "bad-invite" || other !== null;
    return (
      <Screen headed>
        <Column fill>
          <EmptyState
            action={
              badInvite
                ? { title: "Back", icon: "arrow-left", onPress: goBack }
                : { title: "Try again", icon: "refresh-cw", onPress: again }
            }
            body={
              other !== null
                ? other.body
                : badInvite
                  ? "Ask someone in the fissa for a new link or code."
                  : stage.why
            }
            icon="alert-circle"
            secondary={
              badInvite ? undefined : { title: "Back", onPress: goBack }
            }
            title={
              other !== null
                ? other.title
                : badInvite
                  ? "That invite doesn't work"
                  : "Couldn't join the fissa"
            }
            tone="problem"
          />
        </Column>
      </Screen>
    );
  }

  if (songs !== null && songs.length > 0) {
    return <BringASong songs={songs} />;
  }

  const near = party?.nearby.find((found) => found.invite === invite);
  const name =
    near !== undefined
      ? nearbyName(near)
      : inIt && (party.name !== "" || party.host !== null)
        ? partyName(party)
        : "the fissa";
  const joined = stage.at === "joined";
  const steps: Step[] = [
    { label: "Found the room", state: joined ? "done" : "now" },
    {
      label: "Loading the queue",
      state: !joined ? "next" : loaded ? "done" : "now",
    },
    {
      label:
        party?.signedIn === true
          ? "Finding songs you could bring"
          : "Loading your votes",
      state: loaded ? "now" : "next",
    },
  ];

  return (
    <Screen headed
      footer={
        <Column>
          <Button
            disabled={leaving}
            kind="ghost"
            title="Stop joining"
            onPress={() => void stop()}
          />
        </Column>
      }
    >
      <Column fill>
        <Title style={styles.title}>Joining {name}</Title>
        <Steps steps={steps} />
        {slow && (
          <Banner
            action={joined ? { title: "Go in", onPress: toParty } : undefined}
            body="Joining works when your phone is on the same Wi-Fi as the fissa."
            icon="wifi"
            kind="pending"
            title="Still looking for the room"
          />
        )}
        <Loading />
      </Column>
    </Screen>
  );
}

/** The shape of the fissa screen: what plays, then the queue. */
function Loading() {
  const color = useColors();
  return (
    <View
      accessibilityElementsHidden
      importantForAccessibility="no-hide-descendants"
      style={[styles.loading, { borderTopColor: color.line }]}
    >
      <View style={styles.row}>
        <Skeleton width={104} height={104} radius={radius.xl} />
        <View style={styles.lines}>
          <Skeleton width="70%" height={18} />
          <Skeleton width="45%" height={12} />
          <Skeleton height={4} />
        </View>
      </View>
      {[0, 1, 2, 3].map((at) => (
        <View key={at} style={styles.row}>
          <Skeleton width={48} height={48} radius={radius.s} />
          <View style={styles.lines}>
            <Skeleton width="65%" height={14} />
            <Skeleton width="40%" height={10} />
          </View>
        </View>
      ))}
    </View>
  );
}

function BringASong({ songs }: { songs: fissa.Track[] }) {
  const [chosen, setChosen] = useState(songs[0]?.id ?? null);
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  const song = songs.find((track) => track.id === chosen) ?? null;

  const add = async () => {
    if (song === null) {
      return;
    }
    setBusy(true);
    setProblem(null);
    try {
      await act(() => fissa.add(song));
      toParty();
    } catch (error) {
      if (
        error instanceof fissa.FissaError &&
        error.code === "already-queued"
      ) {
        // Someone else brought it: it is in the queue all the same.
        toParty();
        return;
      }
      setProblem(reason(error));
    } finally {
      setBusy(false);
    }
  };

  return (
    <Screen headed
      scroll
      footer={
        <Column gap={space.s}>
          <Button
            busy={busy}
            disabled={song === null}
            icon="music"
            title={
              song === null
                ? "Pick a song"
                : `Add ${short(song.name, 16)} & join`
            }
            onPress={() => void add()}
          />
          <Button
            disabled={busy}
            kind="ghost"
            title="Just listen for now"
            onPress={toParty}
          />
        </Column>
      }
    >
      <Column>
        <View style={styles.head}>
          <Title style={styles.title}>Bring one song to the party</Title>
          <Text tone="muted">From what you play most on Spotify.</Text>
          <SpotifyLink />
        </View>
        <View accessibilityRole="radiogroup" style={styles.songs}>
          {songs.map((track) => (
            <SongChoice
              disabled={busy}
              key={track.id}
              selected={track.id === chosen}
              track={track}
              onPress={() => setChosen(track.id)}
            />
          ))}
        </View>
        {problem !== null && (
          <Banner
            body={`${problem} Pick another one, or just listen for now.`}
            icon="alert-circle"
            kind="problem"
            title="That song didn't get in"
          />
        )}
      </Column>
    </Screen>
  );
}

const styles = StyleSheet.create({
  head: { gap: space.s },
  title: { marginTop: space.l },
  songs: { gap: space.l },
  loading: {
    borderTopWidth: 1,
    paddingTop: space.l,
    gap: space.l,
    flex: 1,
    overflow: "hidden",
  },
  row: { flexDirection: "row", alignItems: "center", gap: space.m },
  lines: { flex: 1, gap: space.s },
});
