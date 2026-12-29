import { Image, useWindowDimensions, View } from "react-native";

import { gradient, useColors } from "@/lib/theme";

interface Props {
  uri: string | null;
  size: number;
}

/**
 * The corner radius of cover art. Spotify's design guidelines fix it: 4 on
 * small and medium devices, 8 on large ones. They also say the art is shown
 * whole, with nothing on top of it and no blur, so this component takes no
 * shape of its own and no children.
 */
export function useCoverRadius(): number {
  return useWindowDimensions().width >= 768 ? 8 : 4;
}

/** A track's cover art, or the theme's gradient when it has none. */
export function Cover({ uri, size }: Props) {
  const color = useColors();
  const shape = { width: size, height: size, borderRadius: useCoverRadius() };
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
