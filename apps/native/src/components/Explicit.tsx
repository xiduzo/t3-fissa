import type { Track } from "fissa-node";
import { Image, type StyleProp, StyleSheet, Text as NativeText, type TextStyle, View } from "react-native";

import { font, type TypeVariant, useColors } from "@/lib/theme";

import { useOnLight } from "./Surface";
import { Text } from "./Text";

// Spotify's own sample badges for South Korea, from its design guidelines:
// one for a dark background and one for a light one.
const nineteen = {
  dark: require("../../assets/images/spotify/19-badge-dark.png") as number,
  light: require("../../assets/images/spotify/19-badge-light.png") as number,
};

/**
 * Whether this phone is in South Korea, as far as it says: its region is
 * South Korea, or its clock is Seoul's. The law there asks for a "19" mark
 * next to an explicit song.
 */
function inSouthKorea(): boolean {
  try {
    const { locale, timeZone } = new Intl.DateTimeFormat().resolvedOptions();
    return /-KR\b/i.test(locale) || timeZone === "Asia/Seoul";
  } catch {
    return false;
  }
}

export const korea = inSouthKorea();

interface Props {
  /** Which mark to draw. Default: "19" in South Korea, "E" everywhere else. */
  mark?: "E" | "19";
}

/**
 * Marks a song that Spotify calls explicit. It stands next to the song's
 * title. Spotify's design guidelines ask for it in South Korea and suggest
 * it everywhere.
 */
export function Explicit({ mark = korea ? "19" : "E" }: Props) {
  const color = useColors();
  const onLight = useOnLight();
  if (mark === "19") {
    return (
      <Image
        accessibilityIgnoresInvertColors
        accessibilityLabel="Explicit, for 19 and older"
        accessible
        source={onLight ? nineteen.light : nineteen.dark}
        style={styles.nineteen}
      />
    );
  }
  return (
    <View
      accessibilityLabel="Explicit"
      accessible
      style={[styles.box, { backgroundColor: onLight ? color.onLightMuted : color.muted }]}
    >
      <NativeText style={[styles.letter, { color: onLight ? color.light : color.background }]}>E</NativeText>
    </View>
  );
}

interface NameProps {
  track: Pick<Track, "name"> & { explicit?: boolean };
  /** A step of the type scale. Default `item`. */
  variant?: TypeVariant;
  /** How many lines the name may take. Default 1. */
  lines?: number;
  center?: boolean;
  /** The name is the heading of what it stands in. */
  header?: boolean;
  style?: StyleProp<TextStyle>;
  /** For the gallery: the mark to draw, whatever the phone's region. */
  mark?: "E" | "19";
}

/** A song's name as Spotify gives it, with the explicit mark after it. */
export function SongName({ track, variant = "item", lines = 1, center = false, header = false, style, mark }: NameProps) {
  return (
    <View style={[styles.name, center && styles.center]}>
      <Text
        accessibilityRole={header ? "header" : undefined}
        center={center}
        numberOfLines={lines}
        variant={variant}
        style={[styles.shrink, style]}
      >
        {track.name}
      </Text>
      {track.explicit === true && <Explicit mark={mark} />}
    </View>
  );
}

/** ", explicit" for a row that reads its song out as one label. */
export function explicitSaid(track: { explicit?: boolean }): string {
  return track.explicit === true ? ", explicit" : "";
}

const styles = StyleSheet.create({
  name: { flexDirection: "row", alignItems: "center", gap: 6, maxWidth: "100%" },
  center: { justifyContent: "center" },
  shrink: { flexShrink: 1 },
  box: { width: 15, height: 15, borderRadius: 3, alignItems: "center", justifyContent: "center" },
  letter: { fontFamily: font.bold, fontSize: 10, lineHeight: 13, textAlign: "center" },
  nineteen: { width: 16, height: 16 },
});
