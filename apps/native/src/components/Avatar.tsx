import { Image, StyleSheet, View } from "react-native";

import { font, gradient, useColors } from "@/lib/theme";

import { useOnLight } from "./Surface";
import { Text } from "./Text";

interface Person {
  /** Their picture. Without one, their initial on the theme's gradient. */
  uri?: string | null;
  name?: string;
}

interface AvatarProps extends Person {
  size?: number;
  /** A ring in the accent colour, for the member themselves or the host. */
  ring?: boolean;
}

export function Avatar({ uri, name = "", size = 44, ring = false }: AvatarProps) {
  const color = useColors();
  const shape = { width: size, height: size, borderRadius: size / 2 };
  const edge = ring ? { borderWidth: 2, borderColor: color.accent } : null;
  if (uri) {
    return (
      <Image
        accessibilityIgnoresInvertColors
        accessibilityLabel={name}
        source={{ uri }}
        style={[shape, edge, { backgroundColor: color.raised }]}
      />
    );
  }
  return (
    <View
      accessibilityLabel={name}
      style={[shape, edge, styles.initial, { backgroundColor: color.gradient[0], backgroundImage: gradient(color) }]}
    >
      <Text style={{ fontFamily: font.bold, fontSize: size * 0.4, lineHeight: size * 0.5, color: color.onAccent }}>
        {name.trim().charAt(0).toUpperCase()}
      </Text>
    </View>
  );
}

interface StackProps {
  people: readonly Person[];
  /** How many faces to show before the rest becomes "+N". Default 3. */
  max?: number;
  size?: number;
  /** How many people there are, when `people` holds only some of them. */
  total?: number;
  /** The soft pill behind the faces, as in the party header. Default true. */
  chip?: boolean;
}

/** Overlapping faces, with a count for the ones that do not fit. */
export function AvatarStack({ people, max = 3, size = 30, total, chip = true }: StackProps) {
  const color = useColors();
  const onLight = useOnLight();
  const shown = people.slice(0, max);
  const more = (total ?? people.length) - shown.length;
  // Each face is cut out of the one before it with a ring in the colour behind.
  const behind = onLight ? color.light : color.background;
  const cut = { borderWidth: 2, borderColor: behind, borderRadius: size / 2 + 2 };
  return (
    <View
      accessibilityLabel={`${total ?? people.length} people`}
      style={[styles.stack, chip && { backgroundColor: onLight ? color.lineOnLight : "#FFFFFF0D", padding: 2 }]}
    >
      {shown.map((person, at) => (
        <View key={at} style={[cut, at > 0 && { marginLeft: -size / 3 - 2 }]}>
          <Avatar {...person} size={size} />
        </View>
      ))}
      {more > 0 && (
        <View style={[cut, shown.length > 0 && { marginLeft: -size / 3 - 2 }]}>
          <View style={[styles.initial, { width: size, height: size, borderRadius: size / 2, backgroundColor: color.accent }]}>
            <Text style={{ fontFamily: font.bold, fontSize: size * 0.37, lineHeight: size * 0.45, color: color.onAccent }}>
              +{more}
            </Text>
          </View>
        </View>
      )}
    </View>
  );
}

const styles = StyleSheet.create({
  initial: { alignItems: "center", justifyContent: "center" },
  stack: { flexDirection: "row", alignItems: "center", alignSelf: "flex-start", borderRadius: 999 },
});
