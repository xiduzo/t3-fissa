import type { ReactNode } from "react";
import { type StyleProp, View, type ViewStyle } from "react-native";

import { gradient, radius, useColors } from "@/lib/theme";

import { OnLight } from "./Surface";

interface Props {
  children: ReactNode;
  /**
   * `plain`: a faint fill. `outline`: a hairline and no fill. `dashed`: an
   * empty place something will appear in. `tint`: the member's own, in the
   * accent colour. `light`: the theme's light colour, text turns dark.
   * `gradient`: a hero card, text turns dark.
   */
  kind?: "plain" | "outline" | "dashed" | "tint" | "light" | "gradient";
  /** Inner padding. Default 16. */
  padding?: number;
  /** Space between children. Default 12. */
  gap?: number;
  style?: StyleProp<ViewStyle>;
}

export function Card({ children, kind = "plain", padding = 16, gap = 12, style }: Props) {
  const color = useColors();
  const look: ViewStyle =
    kind === "plain"
      ? { backgroundColor: color.surface }
      : kind === "outline"
        ? { borderWidth: 1, borderColor: color.line }
        : kind === "dashed"
          ? { borderWidth: 1, borderColor: "#FFFFFF20", borderStyle: "dashed" }
          : kind === "tint"
            ? { backgroundColor: color.tint, borderWidth: 1, borderColor: color.tintLine }
            : kind === "light"
              ? { backgroundColor: color.light }
              : { backgroundColor: color.gradient[0], backgroundImage: gradient(color) };
  const card = <View style={[{ borderRadius: radius.xl, padding, gap }, look, style]}>{children}</View>;
  return kind === "light" || kind === "gradient" ? <OnLight>{card}</OnLight> : card;
}
