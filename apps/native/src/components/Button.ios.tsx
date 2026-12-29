import { Button as SwiftButton, HStack, Image, ProgressView, Text } from "@expo/ui/swift-ui";
import {
  buttonBorderShape,
  buttonStyle,
  controlSize,
  disabled as off,
  font,
  foregroundStyle,
  frame,
} from "@expo/ui/swift-ui/modifiers";

import { useColors } from "@/lib/theme";

import type { ButtonProps } from "./Button.types";
import { symbol } from "./Icon";
import { Native } from "./Native";
import { useOnLight } from "./Surface";

const styles = {
  primary: "borderedProminent",
  outline: "bordered",
  quiet: "bordered",
  ghost: "borderless",
} as const;

/** A SwiftUI button in the party's colour. */
export function Button({
  title,
  onPress,
  kind = "primary",
  size = "large",
  tone = "accent",
  icon,
  busy = false,
  disabled = false,
  label,
}: ButtonProps) {
  const color = useColors();
  const onLight = useOnLight();
  const large = size === "large";
  const image = icon === undefined ? undefined : symbol(icon);
  // SwiftUI writes white on a filled button. On the party's bright accent that
  // cannot be read, so a filled button that can be pressed gets the dark ink.
  // On a light surface the button itself is dark, and its ink is light.
  const filledInk = onLight && tone !== "problem" ? color.light : color.onAccent;
  const ink = kind === "primary" && !disabled && !busy ? [foregroundStyle(filledInk)] : [];
  return (
    <Native label={label} tone={tone} wide={large}>
      <SwiftButton
        modifiers={[
          buttonStyle(styles[kind]),
          buttonBorderShape("capsule"),
          controlSize(large ? "large" : "small"),
          off(disabled || busy),
        ]}
        onPress={onPress}
        role={tone === "problem" && kind !== "primary" ? "destructive" : "default"}
      >
        <HStack modifiers={large ? [frame({ maxWidth: Number.POSITIVE_INFINITY, minHeight: 32 })] : []} spacing={8}>
          {busy ? (
            <ProgressView modifiers={[controlSize("small")]} />
          ) : (
            image !== undefined && <Image modifiers={ink} size={large ? 17 : 13} systemName={image} />
          )}
          <Text modifiers={[font({ weight: "semibold", size: large ? 17 : 13 }), ...ink]}>{title}</Text>
        </HStack>
      </SwiftButton>
    </Native>
  );
}
