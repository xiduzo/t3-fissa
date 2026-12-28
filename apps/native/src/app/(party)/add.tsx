import { Redirect, router, useLocalSearchParams } from "expo-router";
import * as fissa from "fissa-node";
import { useEffect, useState } from "react";
import { FlatList, StyleSheet, View } from "react-native";

import { Banner } from "@/components/Banner";
import { Button } from "@/components/Button";
import { Card } from "@/components/Card";
import { EmptyState } from "@/components/EmptyState";
import { Icon } from "@/components/Icon";
import { IconButton } from "@/components/IconButton";
import { OutOfSpots } from "@/components/party/OutOfSpots";
import { SongRow, SongRowsLoading } from "@/components/party/SongRow";
import { SpotifyCard } from "@/components/party/SpotifyCard";
import { type Asked, useAsked } from "@/components/party/useAsked";
import { artistsOf, codeOf, needsSpotify, refusal, songs } from "@/components/party/words";
import { Screen } from "@/components/Screen";
import { SearchField } from "@/components/SearchField";
import { Segmented } from "@/components/Segmented";
import { Text, Title } from "@/components/Text";
import { clock, timeOfDay } from "@/lib/format";
import { act, useParty } from "@/lib/party";
import { space, useColors } from "@/lib/theme";

/** Wait this long after the last key before asking Spotify. */
const PAUSE_MS = 350;

type Show = "room" | "playlists";

const shows: readonly { key: Show; label: string }[] = [
  { key: "room", label: "For this room" },
  { key: "playlists", label: "Your playlists" },
];

const searchFor = (query: string) => fissa.search(query);
const suggest = () => fissa.suggestions();
const listPlaylists = () => fissa.playlists();

/** "Add songs": search Spotify, or pick from what fits and from your playlists. */
export default function Add() {
  const party = useParty();
  const color = useColors();
  const params = useLocalSearchParams<{ show?: string }>();
  const [show, setShow] = useState<Show>(params.show === "playlists" ? "playlists" : "room");
  // The tab stays open between visits, so a later "pick a playlist" arrives as a new parameter.
  useEffect(() => {
    if (params.show === "playlists") {
      setShow("playlists");
      router.setParams({ show: undefined });
    }
  }, [params.show]);
  const [query, setQuery] = useState("");
  /** The songs added on this visit, by id. */
  const [added, setAdded] = useState<readonly string[]>([]);
  /** How many songs each playlist gave on this visit, by its id. */
  const [filled, setFilled] = useState<Readonly<Record<string, number>>>({});
  /** The songs and playlists an answer is still awaited for. */
  const [pending, setPending] = useState<readonly string[]>([]);
  const [message, setMessage] = useState<string | null>(null);
  /** The song the member has no spot for, while they choose what to swap. */
  const [swap, setSwap] = useState<fissa.Track | null>(null);
  const [swapping, setSwapping] = useState(false);
  const [swapProblem, setSwapProblem] = useState<string | null>(null);
  /** Spotify refused a call because the sign-in is no longer good. */
  const [lost, setLost] = useState(false);

  const asked = query.trim();
  const can = party?.signedIn === true && party.invite !== null && !lost;
  const [found, searchAgain] = useAsked(can && asked !== "" ? asked : null, searchFor, PAUSE_MS);
  const [suggested, suggestAgain] = useAsked(can ? "room" : null, suggest);
  const [lists, listAgain] = useAsked(can && show === "playlists" ? "mine" : null, listPlaylists);

  if (party === null) {
    return (
      <Screen tabbed>
        <Head />
        <SongRowsLoading />
      </Screen>
    );
  }
  if (party.over) {
    return <Redirect href="/recap" />;
  }
  if (party.invite === null) {
    return <Redirect href="/" />;
  }

  const queue = party.queue;
  const closed = party.ending !== null;
  const noExplicit = party.rules?.explicit === false;
  const signedOut =
    lost || [found, suggested, lists].some((each) => each.status === "failed" && needsSpotify(each.error));

  const wait = <T,>(id: string, action: () => Promise<T>): Promise<T> => {
    setMessage(null);
    setPending((before) => [...before, id]);
    return act(action).finally(() => setPending((before) => before.filter((each) => each !== id)));
  };
  const fail = (error: unknown) => {
    if (needsSpotify(error)) {
      setLost(true);
    } else {
      setMessage(refusal(error));
    }
  };

  const add = (track: fissa.Track) => {
    wait(track.id, () => fissa.add(track))
      .then(() => setAdded((before) => [...before, track.id]))
      .catch((error: unknown) => {
        if (codeOf(error) === "out-of-spots") {
          setSwapProblem(null);
          setSwap(track);
        } else {
          fail(error);
        }
      });
  };
  const takeBack = (track: fissa.Track) => {
    wait(track.id, () => fissa.takeBack(track.id))
      .then(() => setAdded((before) => before.filter((id) => id !== track.id)))
      .catch(fail);
  };
  const vote = (track: fissa.Track, to: fissa.Vote) => {
    wait(track.id, () => fissa.vote(track.id, to)).catch(fail);
  };
  const fill = (list: fissa.Playlist) => {
    wait(list.id, () => fissa.addPlaylist(list.id))
      .then((count) => {
        setFilled((before) => ({ ...before, [list.id]: (before[list.id] ?? 0) + count }));
        if (count === 0) {
          setMessage(
            `Nothing from ${list.name} could be added. Its songs already wait, the room's rules keep them out, or you're out of spots.`,
          );
        }
      })
      .catch(fail);
  };
  const swapFor = (takeOut: string) => {
    if (swap === null) {
      return;
    }
    const track = swap;
    setSwapping(true);
    setSwapProblem(null);
    act(async () => {
      await fissa.takeBack(takeOut);
      await fissa.add(track);
    })
      .then(() => {
        setAdded((before) => [...before.filter((id) => id !== takeOut), track.id]);
        setSwap(null);
      })
      .catch((error: unknown) => setSwapProblem(refusal(error)))
      .finally(() => setSwapping(false));
  };

  if (swap !== null) {
    return (
      <OutOfSpots
        busy={swapping}
        onBack={() => setSwap(null)}
        onSwap={swapFor}
        party={party}
        problem={swapProblem}
        track={swap}
      />
    );
  }

  const count = added.length + Object.values(filled).reduce((sum, each) => sum + each, 0);
  /** To "Your songs", and the next visit to this tab counts from zero. */
  const done = () => {
    setAdded([]);
    setFilled({});
    setQuery("");
    router.push("/songs");
  };
  // Above the list, not at the bottom: there the tab bar is.
  const tally =
    count === 0 ? null : (
      <Card kind="light" style={styles.added}>
        <View accessibilityLiveRegion="polite" style={styles.text}>
          <Text variant="item">{songs(count)} added</Text>
          <Text tone="muted" variant="caption">
            See when each one plays in Your songs.
          </Text>
        </View>
        <Button label="Done, show your songs" onPress={done} size="small" title="Done" />
      </Card>
    );

  if (!party.signedIn || signedOut) {
    return (
      <Screen tabbed>
        <Head />
        {tally}
        <SpotifyCard
          onSignedIn={() => {
            setLost(false);
            searchAgain();
            suggestAgain();
            listAgain();
          }}
          signedOut={signedOut}
        />
      </Screen>
    );
  }

  /** What the member can do with a song, at the right end of its row. */
  const control = (track: fissa.Track, round: boolean) => {
    const busy = pending.includes(track.id);
    const waiting = queue.find((each) => each.track.id === track.id);
    if (waiting?.addedByMe === true) {
      // A song added a moment ago can be taken back. An older one keeps its votes.
      if (added.includes(track.id)) {
        return (
          <IconButton
            disabled={busy}
            icon="check"
            kind="filled"
            label={`Take ${track.name} back out`}
            onPress={() => takeBack(track)}
            selected
            size={36}
          />
        );
      }
      return (
        <View
          accessibilityLabel={`${track.name} is already yours in the queue`}
          accessible
          style={[styles.check, { backgroundColor: color.accent }]}
        >
          <Icon color={color.onAccent} name="check" size={18} />
        </View>
      );
    }
    if (waiting !== undefined) {
      const voted = waiting.myVote === "up";
      return (
        <Button
          disabled={busy}
          icon={voted ? "check" : "arrow-up"}
          kind="quiet"
          label={voted ? `Take your vote for ${track.name} back` : `Vote ${track.name} up`}
          onPress={() => vote(track, voted ? "cleared" : "up")}
          size="small"
          title={voted ? "Voted" : "Vote"}
        />
      );
    }
    const refused = closed || (noExplicit && track.explicit);
    const label = refused
      ? closed
        ? `${track.name} can't be added: the fissa is wrapping up`
        : `${track.name} can't be added: this room keeps explicit songs out`
      : `Add ${track.name}`;
    if (round) {
      return (
        <IconButton
          disabled={busy || refused}
          icon="plus"
          kind="outline"
          label={label}
          onPress={() => add(track)}
          size={36}
        />
      );
    }
    return (
      <Button disabled={busy || refused} icon="plus" label={label} onPress={() => add(track)} size="small" title="Add" />
    );
  };

  /** The line under a song's name: who it is by, and what the room knows of it. */
  const second = (track: fissa.Track) => {
    const at = queue.findIndex((each) => each.track.id === track.id);
    const waiting = queue[at];
    const what =
      waiting !== undefined
        ? waiting.addedByMe
          ? "already yours in the queue"
          : `already queued at #${at + 1}`
        : noExplicit && track.explicit
          ? "explicit, not in this room"
          : clock(track.durationMs);
    return `${artistsOf(track)} · ${what}`;
  };

  const tracks = (answer: Asked<fissa.Track[]>, round: boolean, none: { title: string; body: string }, again: () => void) => {
    if (answer.status === "failed") {
      return (
        <EmptyState
          action={{ title: "Try again", onPress: again }}
          body={refusal(answer.error)}
          icon="cloud-off"
          title="Spotify didn't come through"
          tone="problem"
        />
      );
    }
    if (answer.status !== "done") {
      return <SongRowsLoading cover={round ? 56 : 48} />;
    }
    if (answer.value.length === 0) {
      return <EmptyState body={none.body} icon={round ? "music" : "search"} title={none.title} />;
    }
    return (
      <FlatList
        contentContainerStyle={styles.list}
        data={answer.value}
        keyboardDismissMode="on-drag"
        keyboardShouldPersistTaps="handled"
        keyExtractor={(track) => track.id}
        renderItem={({ item }) => (
          <SongRow
            cover={round ? 56 : 48}
            dim={noExplicit && item.explicit && !queue.some((each) => each.track.id === item.id)}
            second={second(item)}
            track={item}
          >
            {control(item, round)}
          </SongRow>
        )}
        showsVerticalScrollIndicator={false}
        style={styles.fill}
      />
    );
  };

  const playlists = () => {
    if (lists.status === "failed") {
      return (
        <EmptyState
          action={{ title: "Try again", onPress: listAgain }}
          body={refusal(lists.error)}
          icon="cloud-off"
          title="Spotify didn't come through"
          tone="problem"
        />
      );
    }
    if (lists.status !== "done") {
      return <SongRowsLoading />;
    }
    if (lists.value.length === 0) {
      return (
        <EmptyState
          body="Make one in Spotify, or search for a song here."
          icon="list"
          title="No playlists on your Spotify"
        />
      );
    }
    return (
      <FlatList
        contentContainerStyle={styles.list}
        data={lists.value}
        keyboardShouldPersistTaps="handled"
        keyExtractor={(list) => list.id}
        renderItem={({ item }) => {
          const gave = filled[item.id];
          return (
            <SongRow second={gave === undefined ? songs(item.tracks) : `${songs(gave)} added`} track={item}>
              <Button
                busy={pending.includes(item.id)}
                disabled={closed}
                icon="plus"
                kind="quiet"
                label={`Add songs from ${item.name}`}
                onPress={() => fill(item)}
                size="small"
                title="Add"
              />
            </SongRow>
          );
        }}
        showsVerticalScrollIndicator={false}
        style={styles.fill}
      />
    );
  };

  const spots = party.spots;
  const limited = !party.isHost && spots.limit > 0;
  const left = spots.limit - spots.used;

  return (
    <Screen gap={space.m} tabbed>
      <Head />
      <SearchField onChangeText={setQuery} value={query} />
      {tally}
      {asked === "" && <Segmented onChange={setShow} options={shows} value={show} />}
      {closed ? (
        <Banner
          body="No new songs tonight. You can still vote."
          icon="moon"
          kind="pending"
          title="The fissa is wrapping up"
        />
      ) : (
        limited && (
          <Text tone="faint" variant="caption">
            {left > 0
              ? `${left} of ${spots.limit} spots left this hour`
              : spots.freesAtMs === null
                ? "No spots left this hour"
                : `No spots left this hour · a new one at ${timeOfDay(spots.freesAtMs)}`}
          </Text>
        )
      )}
      {message !== null && (
        <Banner
          action={{ title: "OK", onPress: () => setMessage(null) }}
          icon="alert-circle"
          kind="problem"
          title={message}
        />
      )}
      <View style={styles.fill}>
        {asked !== ""
          ? tracks(
              found,
              false,
              { title: `No songs called "${asked}"`, body: "Check the spelling, or try the artist's name." },
              searchAgain,
            )
          : show === "room"
            ? tracks(
                suggested,
                true,
                { title: "Nothing to suggest yet", body: "Search for a song, or pick one of your playlists." },
                suggestAgain,
              )
            : playlists()}
      </View>
    </Screen>
  );
}

function Head() {
  return <Title>Add songs</Title>;
}

const styles = StyleSheet.create({
  fill: { flex: 1 },
  list: { paddingBottom: space.l },
  text: { flex: 1, gap: 2 },
  added: { flexDirection: "row", alignItems: "center" },
  check: { width: 36, height: 36, borderRadius: 18, alignItems: "center", justifyContent: "center" },
});
