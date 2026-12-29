import { useSyncExternalStore } from "react";
import { AppState, Image, Linking, Platform, Pressable, StyleSheet } from "react-native";

import { useColors } from "@/lib/theme";

import { Icon } from "./Icon";
import { Text } from "./Text";

// Spotify's own full logo in white, for dark backgrounds, from the package
// on their design guidelines page. Not to be recoloured, stretched or cut.
const logo = require("../../assets/images/spotify/full-logo-white.png") as number;

/** The logo is 480 by 131. Spotify asks for at least 70 wide. */
const WIDTH = 78;
const HEIGHT = (WIDTH * 131) / 480;

/** Where Spotify's own app is in the phone's store. */
const STORE =
  Platform.OS === "ios" ? "https://apps.apple.com/app/id324684580" : "market://details?id=com.spotify.music";

/** What a link shows in Spotify. With none of these it opens Spotify itself. */
export interface SpotifyPlace {
  /** The Spotify id of a track. */
  track?: string;
  /** The Spotify id of a playlist. */
  playlist?: string;
  /** Words to look up in Spotify, as the member typed them. */
  search?: string;
}

function addresses({ track, playlist, search }: SpotifyPlace): { app: string; web: string } {
  if (track !== undefined) {
    return { app: `spotify:track:${track}`, web: `https://open.spotify.com/track/${track}` };
  }
  if (playlist !== undefined) {
    return { app: `spotify:playlist:${playlist}`, web: `https://open.spotify.com/playlist/${playlist}` };
  }
  if (search !== undefined && search !== "") {
    const words = encodeURIComponent(search);
    return { app: `spotify:search:${words}`, web: `https://open.spotify.com/search/${words}` };
  }
  return { app: "spotify://", web: "https://open.spotify.com" };
}

/**
 * Opens a place in the Spotify app. On a phone without the app it opens the
 * store, where Spotify's design guidelines send such a member, and Spotify's
 * site when the phone has no store.
 */
export async function openInSpotify(place: SpotifyPlace = {}): Promise<void> {
  const { app, web } = addresses(place);
  for (const address of Platform.OS === "web" ? [web] : [app, STORE, web]) {
    try {
      await Linking.openURL(address);
      return;
    } catch {
      // Nothing on this phone opens that address. Try the next one.
    }
  }
}

// Whether the Spotify app is on this phone. Null until the phone has said,
// and in a build that may not ask (see the two entries in `app.json`).
let installed: boolean | null = null;
let watching = false;
const listeners = new Set<() => void>();

function look(): void {
  if (Platform.OS === "web") {
    return;
  }
  Linking.canOpenURL("spotify://").then(
    (can) => {
      if (can !== installed) {
        installed = can;
        for (const listener of listeners) {
          listener();
        }
      }
    },
    // iOS refuses the question in a build that does not list the scheme.
    () => undefined,
  );
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  if (!watching) {
    watching = true;
    look();
    // The member may come back from the store with Spotify installed.
    AppState.addEventListener("change", (state) => {
      if (state === "active") {
        look();
      }
    });
  }
  return () => {
    listeners.delete(listener);
  };
}

/** False when this phone said it has no Spotify app. True when it has one, or did not say. */
export function useSpotifyInstalled(): boolean {
  return (
    useSyncExternalStore(
      subscribe,
      () => installed,
      () => null,
    ) !== false
  );
}

interface Props extends SpotifyPlace {
  /** For the gallery: whether the phone has Spotify, without asking the phone. */
  installed?: boolean;
}

/**
 * Says the music comes from Spotify and links back to it there. Spotify's
 * developer policy asks for both wherever its covers and titles show: the
 * logo as attribution, and a link to the content on Spotify. One stands with
 * a song that plays or is looked at, and one above each list of songs.
 *
 * The words are Spotify's: "OPEN SPOTIFY" on a phone that has the app, "GET
 * SPOTIFY FREE" on one that does not.
 */
export function SpotifyLink({ installed: forced, ...place }: Props) {
  const color = useColors();
  const onPhone = useSpotifyInstalled();
  const has = forced ?? onPhone;
  const shows =
    place.track !== undefined
      ? "Shows this song in Spotify"
      : place.playlist !== undefined
        ? "Shows this playlist in Spotify"
        : place.search !== undefined && place.search !== ""
          ? "Shows these songs in Spotify"
          : "Opens the Spotify app";
  return (
    <Pressable
      accessibilityHint={has ? shows : "Opens the store, where Spotify is free"}
      accessibilityLabel={has ? "Open Spotify" : "Get Spotify free"}
      accessibilityRole="link"
      hitSlop={10}
      onPress={() => void openInSpotify(place)}
      style={({ pressed }) => [styles.link, pressed && styles.pressed]}
    >
      <Image accessibilityIgnoresInvertColors source={logo} style={styles.logo} />
      <Text tone="muted" variant="captionStrong" style={styles.words}>
        {has ? "OPEN SPOTIFY" : "GET SPOTIFY FREE"}
      </Text>
      <Icon color={color.muted} name="external-link" size={12} />
    </Pressable>
  );
}

const styles = StyleSheet.create({
  // Half the icon's height stays clear around the logo: 6 and 6 beside it,
  // and 3 here on top of the 8 or more that what holds the link leaves.
  link: { flexDirection: "row", alignItems: "center", gap: 6, alignSelf: "flex-start", paddingVertical: 3 },
  logo: { width: WIDTH, height: HEIGHT, marginRight: 6 },
  words: { fontSize: 10, lineHeight: 12, letterSpacing: 0.4 },
  pressed: { opacity: 0.6 },
});
