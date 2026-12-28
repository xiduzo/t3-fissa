import type { Speaker } from "fissa-node";
import { Pressable, StyleSheet } from "react-native";

import { Icon, type IconName } from "@/components/Icon";
import { Row } from "@/components/Row";
import { useColors } from "@/lib/theme";

/** An icon for what Spotify calls a kind of speaker. */
function iconFor(kind: string): IconName {
  switch (kind.toLowerCase()) {
    case "tv":
      return "tv";
    case "smartphone":
      return "smartphone";
    case "tablet":
      return "tablet";
    case "computer":
      return "monitor";
    default:
      return "speaker";
  }
}

function hintFor(speaker: Speaker): string {
  if (speaker.id === null) {
    return "Spotify can't play on this one from here";
  }
  return speaker.isActive ? "Spotify is open on it now" : "Ready to play";
}

interface Props {
  speaker: Speaker;
  selected: boolean;
  onPress: () => void;
  disabled?: boolean;
}

/** One speaker of the list the member picks one from. */
export function SpeakerChoice({
  speaker,
  selected,
  onPress,
  disabled = false,
}: Props) {
  const color = useColors();
  const hint = hintFor(speaker);
  const off = speaker.id === null;
  return (
    <Pressable
      accessibilityLabel={`${speaker.name}, ${hint}`}
      accessibilityRole="radio"
      accessibilityState={{ selected, disabled: off || disabled }}
      disabled={off || disabled}
      onPress={onPress}
      style={({ pressed }) => pressed && styles.pressed}
    >
      <Row
        dim={off}
        divider={false}
        hint={hint}
        icon={iconFor(speaker.kind)}
        label={speaker.name}
        large
        right={
          selected ? (
            <Icon name="check-circle" size={22} color={color.accent} />
          ) : undefined
        }
      />
    </Pressable>
  );
}

const styles = StyleSheet.create({
  pressed: { opacity: 0.7 },
});
