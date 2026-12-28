import type { Track } from "fissa-node";
import { Pressable, StyleSheet, View } from "react-native";

import { Cover } from "@/components/Cover";
import { Icon } from "@/components/Icon";
import { Text } from "@/components/Text";
import { radius, useColors } from "@/lib/theme";

interface Props {
  track: Track;
  selected: boolean;
  onPress: () => void;
  disabled?: boolean;
}

/** One song of a short list the member picks one from. */
export function SongChoice({
  track,
  selected,
  onPress,
  disabled = false,
}: Props) {
  const color = useColors();
  const artists = track.artists.join(", ");
  return (
    <Pressable
      accessibilityLabel={
        artists === "" ? track.name : `${track.name}, ${artists}`
      }
      accessibilityRole="radio"
      accessibilityState={{ selected, disabled }}
      disabled={disabled}
      onPress={onPress}
      style={({ pressed }) => [styles.row, pressed && styles.pressed]}
    >
      <Cover uri={track.image} size={72} radius={radius.m} />
      <View style={styles.text}>
        <Text numberOfLines={1} variant="item" style={styles.name}>
          {track.name}
        </Text>
        <Text numberOfLines={1} variant="small" tone="muted">
          {artists}
        </Text>
      </View>
      <View
        style={[
          styles.radio,
          selected
            ? { backgroundColor: color.accent, borderColor: color.accent }
            : { borderColor: color.accent },
        ]}
      >
        {selected && <Icon name="check" size={14} color={color.onAccent} />}
      </View>
    </Pressable>
  );
}

const styles = StyleSheet.create({
  row: { flexDirection: "row", alignItems: "center", gap: 14, minHeight: 72 },
  text: { flex: 1, gap: 4 },
  name: { fontSize: 16, lineHeight: 19 },
  radio: {
    width: 26,
    height: 26,
    borderRadius: 13,
    borderWidth: 2,
    alignItems: "center",
    justifyContent: "center",
  },
  pressed: { opacity: 0.7 },
});
