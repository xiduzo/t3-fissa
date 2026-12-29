import { Image, Linking, Pressable, StyleSheet } from "react-native";

import { useColors } from "@/lib/theme";

import { Icon } from "./Icon";
import { Text } from "./Text";

// Spotify's own full logo in white, for dark backgrounds, from the package
// on their design guidelines page. Not to be recoloured, stretched or cut.
const logo = require("../../assets/images/spotify/full-logo-white.png") as number;

/** The logo is 480 by 131. Spotify asks for at least 70 wide. */
const WIDTH = 78;
const HEIGHT = (WIDTH * 131) / 480;

interface Props {
  /** The Spotify id of the track to open. */
  track: string;
}

/** Opens a track in the Spotify app, or on Spotify's site without the app. */
export function openInSpotify(track: string): void {
  Linking.openURL(`spotify:track:${track}`).catch(() =>
    Linking.openURL(`https://open.spotify.com/track/${track}`).catch(() => undefined),
  );
}

/**
 * Says the music comes from Spotify and links back to the track there.
 * Spotify's developer policy asks for both wherever its covers and titles
 * show: the logo as attribution, and a link to the content on Spotify.
 */
export function SpotifyLink({ track }: Props) {
  const color = useColors();
  return (
    <Pressable
      accessibilityLabel="Open Spotify"
      accessibilityHint="Shows this song in Spotify"
      accessibilityRole="link"
      hitSlop={10}
      onPress={() => openInSpotify(track)}
      style={({ pressed }) => [styles.link, pressed && styles.pressed]}
    >
      <Image accessibilityIgnoresInvertColors source={logo} style={styles.logo} />
      <Text tone="muted" variant="captionStrong" style={styles.words}>
        OPEN SPOTIFY
      </Text>
      <Icon color={color.muted} name="external-link" size={12} />
    </Pressable>
  );
}

const styles = StyleSheet.create({
  link: { flexDirection: "row", alignItems: "center", gap: 6, alignSelf: "flex-start" },
  // Half the icon's height stays clear around the logo.
  logo: { width: WIDTH, height: HEIGHT, marginRight: 6 },
  words: { fontSize: 10, lineHeight: 12, letterSpacing: 0.4 },
  pressed: { opacity: 0.6 },
});
