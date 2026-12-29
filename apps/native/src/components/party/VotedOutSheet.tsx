import * as SecureStore from "expo-secure-store";
import * as fissa from "fissa-node";
import { useEffect, useState } from "react";
import { StyleSheet, View } from "react-native";

import { Button } from "@/components/Button";
import { Cover } from "@/components/Cover";
import { Icon } from "@/components/Icon";
import { Sheet } from "@/components/Sheet";
import { SpotifyLink } from "@/components/SpotifyLink";
import { Text } from "@/components/Text";
import { act } from "@/lib/party";
import { useColors } from "@/lib/theme";

import { SongRow } from "./SongRow";
import { type Asked, useAsked } from "./useAsked";
import { useLast } from "./useLast";
import { artistsOf, refusal } from "./words";

/** Where the app keeps which voted-out songs it already told the member about. */
const SHOWN = "fissa.voted-out-shown";
/** Secure storage holds small values: remember only the newest ones. */
const KEEP = 24;
/** A song voted out longer ago than this is no longer news. */
const NEWS_MS = 6 * 60 * 60_000;

/**
 * The oldest of this member's voted-out songs that the app did not tell
 * them about yet, and a way to mark it as told. Remembers across restarts.
 */
export function useVotedOut(
  votedOut: readonly fissa.VotedOut[],
  now: number,
): { next: fissa.VotedOut | null; dismiss: (id: string) => void } {
  // Null until the remembered ones are read: nothing shows before that.
  const [shown, setShown] = useState<readonly string[] | null>(null);

  useEffect(() => {
    let current = true;
    SecureStore.getItemAsync(SHOWN)
      .then((kept) => {
        const ids: unknown = kept === null ? [] : JSON.parse(kept);
        return Array.isArray(ids) ? ids.filter((id): id is string => typeof id === "string") : [];
      })
      .catch(() => [])
      .then((ids) => {
        if (current) {
          setShown(ids);
        }
      });
    return () => {
      current = false;
    };
  }, []);

  const next =
    shown === null ? null : (votedOut.find((out) => !shown.includes(out.id) && now - out.atMs < NEWS_MS) ?? null);

  const dismiss = (id: string) => {
    const after = [...(shown ?? []), id].slice(-KEEP);
    setShown(after);
    // If this fails the member hears about the song once more after a restart.
    SecureStore.setItemAsync(SHOWN, JSON.stringify(after)).catch(() => undefined);
  };

  return { next, dismiss };
}

const suggest = () => fissa.suggestions();

interface Props {
  /** The song the room voted out. Null closes the sheet. */
  out: fissa.VotedOut | null;
  /** Whether this device can ask Spotify for other songs. */
  signedIn: boolean;
  /** The ids of the songs that wait, so a pick is not offered twice. */
  queued: readonly string[];
  /** The member has seen it. */
  onClose: () => void;
  /** The member wants to look for another song. */
  onFind: () => void;
}

function picks(asked: Asked<fissa.Track[]>, queued: readonly string[], lost: string | undefined): fissa.Track[] {
  if (asked.status !== "done") {
    return [];
  }
  return asked.value.filter((track) => track.id !== lost && !queued.includes(track.id)).slice(0, 2);
}

/** "<song> didn't make it": the room voted a song of this member out. */
export function VotedOutSheet({ out, signedIn, queued, onClose, onFind }: Props) {
  const color = useColors();
  const shown = useLast(out);
  const [asked] = useAsked(out !== null && signedIn ? out.id : null, suggest);
  const [added, setAdded] = useState<readonly string[]>([]);
  const [problem, setProblem] = useState<string | null>(null);
  if (shown === null) {
    return null;
  }

  const add = (track: fissa.Track) => {
    setProblem(null);
    setAdded((before) => [...before, track.id]);
    act(() => fissa.add(track)).catch((error: unknown) => {
      setAdded((before) => before.filter((id) => id !== track.id));
      setProblem(refusal(error));
    });
  };
  const close = () => {
    setProblem(null);
    onClose();
  };
  // A pick the member just added stays in the list, with a check.
  const offered = picks(
    asked,
    queued.filter((id) => !added.includes(id)),
    shown.track.id,
  );

  return (
    <Sheet onClose={close} tone="dark" visible={out !== null}>
      <View style={styles.song}>
        <Cover size={64} uri={shown.track.image} />
        <View style={styles.text}>
          <Text accessibilityRole="header" variant="subhead">
            {shown.track.name} didn't make it
          </Text>
          <Text tone="muted" variant="small">
            The room voted it down.
          </Text>
          <SpotifyLink track={shown.track.id} />
        </View>
      </View>

      <View style={styles.spot}>
        <Icon color={color.ok} name="rotate-ccw" size={16} />
        <Text variant="small">You got your spot back.</Text>
      </View>

      {offered.length > 0 && (
        <View style={styles.picks}>
          {offered.map((track) => {
            const done = added.includes(track.id);
            return (
              <SongRow cover={40} key={track.id} second={artistsOf(track)} track={track}>
                <Button
                  disabled={done}
                  icon={done ? "check" : "plus"}
                  kind={done ? "quiet" : "primary"}
                  label={done ? `${track.name} is added` : `Add ${track.name}`}
                  onPress={() => add(track)}
                  size="small"
                  title={done ? "Added" : "Add"}
                />
              </SongRow>
            );
          })}
        </View>
      )}
      {problem !== null && (
        <Text accessibilityRole="alert" tone="problem" variant="small">
          {problem}
        </Text>
      )}

      <View>
        <Button onPress={onFind} title="Find another song" />
        <Button kind="ghost" onPress={close} title="No thanks" />
      </View>
    </Sheet>
  );
}

const styles = StyleSheet.create({
  song: { flexDirection: "row", alignItems: "center", gap: 14 },
  text: { flex: 1, gap: 8 },
  spot: { flexDirection: "row", alignItems: "center", gap: 10 },
  picks: { gap: 4 },
});
