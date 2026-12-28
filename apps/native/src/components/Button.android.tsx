import {
  CircularProgressIndicator,
  Button as FilledButton,
  FilledTonalButton,
  Icon,
  OutlinedButton,
  Row,
  Text,
  TextButton,
} from "@expo/ui/jetpack-compose";
import { fillMaxWidth, height, size as sized } from "@expo/ui/jetpack-compose/modifiers";

import { useColors } from "@/lib/theme";

import type { ButtonProps } from "./Button.types";
import { drawables } from "./drawables.android";
import { Native } from "./Native";
import { useOnLight } from "./Surface";

const kinds = {
  primary: FilledButton,
  outline: OutlinedButton,
  quiet: FilledTonalButton,
  ghost: TextButton,
} as const;

/** A Material button in the party's colour. */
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
  const Kind = kinds[kind];
  const drawable = icon === undefined ? undefined : drawables[icon];
  // The filled button is the party's exact colour, not the tone Material derives from it.
  const fill = tone === "problem" ? color.problem : onLight ? color.onLight : color.accent;
  const ink = onLight && tone !== "problem" ? color.light : color.onAccent;
  return (
    <Native label={label} tone={tone} wide={large}>
      <Kind
        colors={kind === "primary" ? { containerColor: fill, contentColor: ink } : undefined}
        enabled={!disabled && !busy}
        modifiers={large ? [fillMaxWidth(), height(52)] : [height(36)]}
        onClick={onPress}
      >
        <Row horizontalArrangement={{ spacedBy: 8 }} verticalAlignment="center">
          {busy ? (
            <CircularProgressIndicator modifiers={[sized(18, 18)]} />
          ) : (
            drawable !== undefined && <Icon size={large ? 20 : 16} source={drawable} />
          )}
          <Text style={{ fontSize: large ? 17 : 13, fontWeight: "600" }}>{title}</Text>
        </Row>
      </Kind>
    </Native>
  );
}
