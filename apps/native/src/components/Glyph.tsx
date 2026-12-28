import { Icon as NativeIcon } from "@expo/ui";
import { Platform } from "react-native";

import { drawables } from "./drawables";
import { type IconName, symbol } from "./Icon";

interface Props {
  name: IconName;
  color?: string;
  size?: number;
}

/**
 * An icon inside a platform control, such as a row of a native list. In a
 * React Native view, use `Icon`. On Android it shows only the icons that
 * `drawables` has.
 */
export function Glyph({ name, color, size = 22 }: Props) {
  const source = Platform.OS === "ios" ? symbol(name) : drawables[name];
  if (source === undefined) return null;
  return <NativeIcon color={color} name={source} size={size} />;
}
