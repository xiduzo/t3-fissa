import { Pressable, ScrollView, StyleSheet } from "react-native";

import { useColors } from "@/lib/theme";

import { Text } from "./Text";

interface Props<Key extends string> {
  options: readonly { key: Key; label: string }[];
  value: Key;
  onChange: (key: Key) => void;
}

/** A row of chips of which one is chosen: "For this room / Your playlists / Recent". */
export function Segmented<Key extends string>({ options, value, onChange }: Props<Key>) {
  const color = useColors();
  return (
    <ScrollView
      accessibilityRole="tablist"
      contentContainerStyle={styles.chips}
      horizontal
      showsHorizontalScrollIndicator={false}
      style={styles.scroll}
    >
      {options.map((option) => {
        const chosen = option.key === value;
        return (
          <Pressable
            accessibilityRole="tab"
            accessibilityState={{ selected: chosen }}
            key={option.key}
            onPress={() => onChange(option.key)}
            style={[styles.chip, { backgroundColor: chosen ? color.light : "#FFFFFF12" }]}
          >
            <Text variant="strong" style={{ fontSize: 13, lineHeight: 16, color: chosen ? color.onLight : color.text }}>
              {option.label}
            </Text>
          </Pressable>
        );
      })}
    </ScrollView>
  );
}

const styles = StyleSheet.create({
  scroll: { flexGrow: 0 },
  chips: { gap: 8 },
  chip: { borderRadius: 999, paddingHorizontal: 14, paddingVertical: 8 },
});
