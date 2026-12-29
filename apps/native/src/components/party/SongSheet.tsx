import type { ReactNode } from "react";
import { StyleSheet, View } from "react-native";

import { Cover } from "@/components/Cover";
import { SongName } from "@/components/Explicit";
import { Sheet } from "@/components/Sheet";
import { SpotifyLink, type SpotifyPlace } from "@/components/SpotifyLink";
import { Text } from "@/components/Text";

import { useLast } from "./useLast";

/** A song or a playlist that is not in the queue, as the sheet shows it. */
export interface Looked {
  name: string;
  image: string | null;
  explicit?: boolean;
  /** The line under the name: "Okapi Nights · 3:20". */
  second: string;
  /** Where it is on Spotify. */
  spotify: SpotifyPlace;
}

interface Props {
  /** What to look at. Null closes the sheet. */
  looked: Looked | null;
  onClose: () => void;
  /** What the member can do with it, under the song. */
  children?: ReactNode;
}

/**
 * A closer look at a song or a playlist from a list: its whole name, which a
 * row cuts short, and the link back to it on Spotify. Spotify's rules ask
 * for both.
 */
export function SongSheet({ looked, onClose, children }: Props) {
  // The words stay on the sheet while it slides away.
  const shown = useLast(looked);
  if (shown === null) {
    return null;
  }
  return (
    <Sheet onClose={onClose} tone="dark" visible={looked !== null}>
      <View style={styles.song}>
        <Cover size={88} uri={shown.image} />
        <View style={styles.text}>
          <SongName header lines={3} track={shown} variant="headline" />
          <Text tone="muted" variant="body">
            {shown.second}
          </Text>
          <View style={styles.spotify}>
            <SpotifyLink {...shown.spotify} />
          </View>
        </View>
      </View>
      {children}
    </Sheet>
  );
}

const styles = StyleSheet.create({
  song: { flexDirection: "row", alignItems: "center", gap: 16 },
  text: { flex: 1, gap: 4 },
  spotify: { paddingTop: 6 },
});
