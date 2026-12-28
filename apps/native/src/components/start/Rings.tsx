import { View } from "react-native";

import { useColors } from "@/lib/theme";

const RINGS = [1, 0.71, 0.43] as const;

/** Rings around a dot: the app is looking for fissas in the room. */
export function Rings({ size = 140 }: { size?: number }) {
  const color = useColors();
  const dot = Math.round(size / 7);
  return (
    <View
      accessibilityElementsHidden
      importantForAccessibility="no-hide-descendants"
      style={{
        width: size,
        height: size,
        alignItems: "center",
        justifyContent: "center",
      }}
    >
      {RINGS.map((part) => (
        <View
          key={part}
          style={{
            position: "absolute",
            width: size * part,
            height: size * part,
            borderRadius: (size * part) / 2,
            borderWidth: 1,
            borderColor: color.tintLine,
          }}
        />
      ))}
      <View
        style={{
          width: dot,
          height: dot,
          borderRadius: dot / 2,
          backgroundColor: color.light,
        }}
      />
    </View>
  );
}
