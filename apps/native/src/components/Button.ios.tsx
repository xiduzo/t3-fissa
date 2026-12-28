import { Button as SwiftButton, HStack, Image, ProgressView, Text } from "@expo/ui/swift-ui";
import { buttonBorderShape, buttonStyle, controlSize, disabled as off, font, frame } from "@expo/ui/swift-ui/modifiers";

import type { ButtonProps } from "./Button.types";
import { symbol } from "./Icon";
import { Native } from "./Native";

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
  const large = size === "large";
  const image = icon === undefined ? undefined : symbol(icon);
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
          {busy ? <ProgressView /> : image !== undefined && <Image systemName={image} />}
          <Text modifiers={[font({ weight: "semibold", size: large ? 17 : 13 })]}>{title}</Text>
        </HStack>
      </SwiftButton>
    </Native>
  );
}
