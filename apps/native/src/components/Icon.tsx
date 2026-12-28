import Feather from "@expo/vector-icons/Feather";
import type { ImageProps } from "@expo/ui/swift-ui";
import type { ComponentProps } from "react";

import { useColors } from "@/lib/theme";

import { useOnLight } from "./Surface";

type SFSymbol = NonNullable<ImageProps["systemName"]>;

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

/** The SF Symbol for the icons a native iOS control shows. Others show no icon. */
const symbols: Partial<Record<IconName, SFSymbol>> = {
  "arrow-right": "arrow.right",
  "arrow-up": "arrow.up",
  "arrow-down": "arrow.down",
  check: "checkmark",
  copy: "doc.on.doc",
  "log-out": "rectangle.portrait.and.arrow.right",
  moon: "moon",
  music: "music.note",
  plus: "plus",
  radio: "dot.radiowaves.left.and.right",
  "refresh-cw": "arrow.clockwise",
  share: "square.and.arrow.up",
  "skip-forward": "forward.end",
  speaker: "hifispeaker",
  "trash-2": "trash",
  "user-x": "person.badge.minus",
  award: "rosette",
  zap: "bolt",
};

export function symbol(name: IconName): SFSymbol | undefined {
  return symbols[name];
}
