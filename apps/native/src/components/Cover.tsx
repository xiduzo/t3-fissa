import { Image, View } from "react-native";

import { gradient, radius as radii, useColors } from "@/lib/theme";

interface Props {
  uri: string | null;
  size: number;
  /** Corner radius. Default: 10 up to 64 wide, 16 above. */
  radius?: number;
}

/** A track's cover art, or the theme's gradient when it has none. */
export function Cover({ uri, size, radius }: Props) {
  const color = useColors();
  const shape = { width: size, height: size, borderRadius: radius ?? (size > 64 ? radii.l : radii.s) };
  if (uri === null) {
    return <View style={[shape, { backgroundColor: color.gradient[0], backgroundImage: gradient(color) }]} />;
  }
  return (
    <Image
      accessibilityIgnoresInvertColors
      source={{ uri }}
      style={[shape, { backgroundColor: color.raised }]}
    />
  );
}
