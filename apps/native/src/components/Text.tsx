import { Text as NativeText, type TextProps } from "react-native";

import { type Colors, type, type TypeVariant, useColors } from "@/lib/theme";

import { useOnLight } from "./Surface";

export type Tone = "text" | "muted" | "faint" | "accent" | "onAccent" | "problem" | "warning" | "ok";

/** A tone's colour. On a light surface the neutral tones turn dark. */
export function toneColor(color: Colors, tone: Tone, onLight: boolean): string {
  if (onLight) {
    if (tone === "text") return color.onLight;
    if (tone === "muted" || tone === "faint") return color.onLightMuted;
  }
  return color[tone];
}

interface Props extends TextProps {
  /** A step of the type scale. Default `body`. */
  variant?: TypeVariant;
  tone?: Tone;
  center?: boolean;
}

/** Text in Inter, in a step of the type scale. */
export function Text({ variant = "body", tone = "text", center = false, style, ...rest }: Props) {
  const color = useColors();
  const onLight = useOnLight();
  return (
    <NativeText
      {...rest}
      style={[
        type[variant],
        { color: toneColor(color, tone, onLight) },
        variant === "overline" && { textTransform: "uppercase" },
        center && { textAlign: "center" },
        style,
      ]}
    />
  );
}

/** A screen or sheet title. */
export function Title(props: Omit<Props, "variant">) {
  return <Text accessibilityRole="header" {...props} variant="display" />;
}
