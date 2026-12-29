import { Host } from "@expo/ui";
import type { ReactNode } from "react";
import type { StyleProp, ViewStyle } from "react-native";

import { useColors } from "@/lib/theme";

import { useOnLight } from "./Surface";

interface Props {
  children: ReactNode;
  /** Takes the width it is given; its height follows the control. Default: as large as the control. */
  wide?: boolean;
  /** `problem` tints the control for a destructive action. */
  tone?: "accent" | "problem";
  /** What the control is, for a screen reader, when the control does not say. */
  label?: string;
  style?: StyleProp<ViewStyle>;
}

/**
 * Where a platform control (SwiftUI, Jetpack Compose) sits in a screen. It
 * gives the control the party's colour and the dark or light look of the
 * surface under it.
 */
export function Native({ children, wide = false, tone = "accent", label, style }: Props) {
  const color = useColors();
  const onLight = useOnLight();
  const seed = tone === "problem" ? color.problem : onLight ? color.onLight : color.accent;
  return (
    <Host
      accessibilityLabel={label}
      colorScheme={onLight ? "light" : "dark"}
      // The screen already keeps clear of the edges. Without this, SwiftUI pushes a
      // control down in its own box when it scrolls under the status bar.
      ignoreSafeArea="all"
      matchContents={wide ? { vertical: true } : true}
      seedColor={seed}
      style={[wide && { alignSelf: "stretch" }, style]}
    >
      {children}
    </Host>
  );
}
