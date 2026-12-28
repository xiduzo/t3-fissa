import Feather from "@expo/vector-icons/Feather";
import type { ComponentProps } from "react";

import { useColors } from "@/lib/theme";

import { useOnLight } from "./Surface";

/** A name from the Feather set: https://feathericons.com */
export type IconName = ComponentProps<typeof Feather>["name"];

interface Props {
  name: IconName;
  size?: number;
  /** Defaults to the text colour of the surface it is on. */
  color?: string;
}

export function Icon({ name, size = 20, color }: Props) {
  const theme = useColors();
  const onLight = useOnLight();
  return <Feather name={name} size={size} color={color ?? (onLight ? theme.onLight : theme.text)} />;
}

/** The icon font, for `useFonts` in the root layout. */
export const iconFont = Feather.font;
