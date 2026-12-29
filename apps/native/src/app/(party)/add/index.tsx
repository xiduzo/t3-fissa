import { Redirect, router, Stack, useLocalSearchParams } from "expo-router";
import * as fissa from "fissa-node";
import { type ReactNode, useEffect, useRef, useState } from "react";
import { FlatList, Keyboard, ScrollView, StyleSheet, View } from "react-native";
import type { SearchBarCommands } from "react-native-screens";

import { Banner } from "@/components/Banner";
import { Button } from "@/components/Button";
import { EmptyState } from "@/components/EmptyState";
import { Icon } from "@/components/Icon";
import { IconButton } from "@/components/IconButton";
import { OutOfSpots } from "@/components/party/OutOfSpots";
import { SongRow, SongRowsLoading } from "@/components/party/SongRow";
import { type Looked, SongSheet } from "@/components/party/SongSheet";
import { SpotifyCard } from "@/components/party/SpotifyCard";
import { type Asked, useAsked } from "@/components/party/useAsked";
import { artistsOf, codeOf, needsSpotify, refusal, searchFailure, songs } from "@/components/party/words";
import { Screen } from "@/components/Screen";
import { Segmented } from "@/components/Segmented";
import { SpotifyLink } from "@/components/SpotifyLink";
import { Text } from "@/components/Text";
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
  const search = useRef<SearchBarCommands>(null);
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
  /** The song or playlist the member looks at more closely. */
  const [looked, setLooked] = useState<Looked | null>(null);

  const asked = query.trim();
  const can = party?.signedIn === true && party.invite !== null && !lost;
  // A member without Spotify searches too: someone in the fissa who has it answers.
  const canSearch = can || (party?.signedIn === false && party.invite !== null);
  const [found, searchAgain] = useAsked(canSearch && asked !== "" ? asked : null, searchFor, PAUSE_MS);
  const [suggested, suggestAgain] = useAsked(can ? "room" : null, suggest);
  const [lists, listAgain] = useAsked(can && show === "playlists" ? "mine" : null, listPlaylists);

  if (party === null) {
    return (
      <Screen headed tabbed>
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
  const guest = !party.signedIn;
  const signedOut =
    lost || (!guest && [found, suggested, lists].some((each) => each.status === "failed" && needsSpotify(each.error)));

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
    search.current?.cancelSearch();
    router.push("/songs");
  };
  const tally =
    count === 0 ? null : (
      <>
        <View style={styles.text}>
          <Text variant="subhead">{songs(count)} added</Text>
          <Text tone="muted" variant="small">
            See when each one plays in Your songs.
          </Text>
        </View>
        <Button label="Done, show your songs" onPress={done} size="small" title="Done" />
      </>
    );

  if (signedOut) {
    return (
      <Screen bar={tally} headed scroll tabbed>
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

  const spots = party.spots;
  const limited = !party.isHost && spots.limit > 0;
  const left = spots.limit - spots.used;

  /** What stays above every list and every state of this screen. */
  const above = (
    <View style={styles.above}>
      {asked === "" && !guest && <Segmented onChange={setShow} options={shows} value={show} />}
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
    </View>
  );
  /**
   * What stands above a list of songs or playlists: the same, and Spotify's
   * logo with the link to Spotify, which its rules ask for where its covers
   * and titles show.
   */
  const aboveList = (search?: string) => (
    <View>
      {above}
      <View style={styles.spotify}>
        <SpotifyLink search={search} />
      </View>
    </View>
  );
  /** Opens the closer look at a row, which has the whole name and the link to it on Spotify. */
  const look = (at: Looked) => {
    Keyboard.dismiss();
    setLooked(at);
  };
  /** A state that is not a list, under the same things as a list. */
  const page = (state: ReactNode) => (
    <ScrollView
      contentContainerStyle={styles.page}
      contentInsetAdjustmentBehavior="automatic"
      keyboardDismissMode="on-drag"
      keyboardShouldPersistTaps="handled"
      showsVerticalScrollIndicator={false}
      style={styles.fill}
    >
      {above}
      {state}
    </ScrollView>
  );

  const tracks = (answer: Asked<fissa.Track[]>, round: boolean, none: { title: string; body: string }, again: () => void) => {
    if (answer.status === "failed") {
      const why = searchFailure(answer.error, guest);
      return page(
        <EmptyState
          action={{ title: "Try again", onPress: again }}
          body={why.body}
          icon="cloud-off"
          title={why.title}
          tone="problem"
        />,
      );
    }
    if (answer.status !== "done") {
      return page(<SongRowsLoading cover={round ? 56 : 48} />);
    }
    if (answer.value.length === 0) {
      return page(<EmptyState body={none.body} icon={round ? "music" : "search"} title={none.title} />);
    }
    return (
      <FlatList
        contentContainerStyle={styles.page}
        contentInsetAdjustmentBehavior="automatic"
        data={answer.value}
        ListHeaderComponent={aboveList(round ? undefined : asked)}
        keyboardDismissMode="on-drag"
        keyboardShouldPersistTaps="handled"
        keyExtractor={(track) => track.id}
        renderItem={({ item }) => (
          <SongRow
            cover={round ? 56 : 48}
            dim={noExplicit && item.explicit && !queue.some((each) => each.track.id === item.id)}
            onPress={() =>
              look({
                name: item.name,
                image: item.image,
                explicit: item.explicit,
                second: `${artistsOf(item)} · ${clock(item.durationMs)}`,
                spotify: { track: item.id },
              })
            }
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
      return page(
        <EmptyState
          action={{ title: "Try again", onPress: listAgain }}
          body={refusal(lists.error)}
          icon="cloud-off"
          title="Spotify didn't come through"
          tone="problem"
        />,
      );
    }
    if (lists.status !== "done") {
      return page(<SongRowsLoading />);
    }
    if (lists.value.length === 0) {
      return page(
        <EmptyState
          body="Make one in Spotify, or search for a song here."
          icon="list"
          title="No playlists on your Spotify"
        />,
      );
    }
    return (
      <FlatList
        contentContainerStyle={styles.page}
        contentInsetAdjustmentBehavior="automatic"
        data={lists.value}
        ListHeaderComponent={aboveList()}
        keyboardShouldPersistTaps="handled"
        keyExtractor={(list) => list.id}
        renderItem={({ item }) => {
          const gave = filled[item.id];
          return (
            <SongRow
              onPress={() =>
                look({
                  name: item.name,
                  image: item.image,
                  second: songs(item.tracks),
                  spotify: { playlist: item.id },
                })
              }
              second={gave === undefined ? songs(item.tracks) : `${songs(gave)} added`}
              track={item}
            >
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

  /** What fills the screen under the search field. */
  const content = () => {
    if (asked !== "") {
      return tracks(
        found,
        false,
        { title: `No songs called "${asked}"`, body: "Check the spelling, or try the artist's name." },
        searchAgain,
      );
    }
    if (guest) {
      return page(
        <View style={styles.guest}>
          <SpotifyCard
            onSignedIn={() => {
              setLost(false);
              searchAgain();
              suggestAgain();
              listAgain();
            }}
            signedOut={false}
          />
          <Text tone="muted" variant="small">
            No Spotify? Search for a song above. Someone in the fissa who has Spotify looks it up for you.
          </Text>
        </View>,
      );
    }
    if (show === "room") {
      return tracks(
        suggested,
        true,
        { title: "Nothing to suggest yet", body: "Search for a song, or pick one of your playlists." },
        suggestAgain,
      );
    }
    return playlists();
  };

  return (
    <Screen bar={tally} headed padded={false} tabbed>
      <Stack.SearchBar
        autoCapitalize="none"
        headerIconColor={color.text}
        hideWhenScrolling={false}
        hintTextColor={color.faint}
        onCancelButtonPress={() => setQuery("")}
        onClose={() => setQuery("")}
        onChangeText={(event) => setQuery(event.nativeEvent.text)}
        placeholder="Songs, artists, playlists"
        placement="stacked"
        ref={search}
        textColor={color.text}
        tintColor={color.accent}
      />
      {content()}
      <SongSheet looked={looked} onClose={() => setLooked(null)} />
    </Screen>
  );
}

const styles = StyleSheet.create({
  fill: { flex: 1 },
  page: { paddingHorizontal: space.l, paddingBottom: space.l },
  above: { gap: space.m, paddingTop: space.s, paddingBottom: space.m },
  // Half the logo's height stays clear above and below it.
  spotify: { paddingBottom: space.m },
  guest: { gap: space.m },
  text: { flex: 1, gap: 2 },
  check: { width: 36, height: 36, borderRadius: 18, alignItems: "center", justifyContent: "center" },
});
