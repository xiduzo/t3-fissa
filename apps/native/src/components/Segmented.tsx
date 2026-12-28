import { SegmentedControl } from "@expo/ui/community/segmented-control";

interface Props<Key extends string> {
  options: readonly { key: Key; label: string }[];
  value: Key;
  onChange: (key: Key) => void;
  /** What is chosen, for a screen reader: "Where the songs come from". */
  label?: string;
}

/**
 * The platform's segmented control: "For this room / Your playlists". It keeps
 * the system's own colours: on the accent, the white label could not be read.
 */
export function Segmented<Key extends string>({ options, value, onChange, label }: Props<Key>) {
  return (
    <SegmentedControl
      accessibilityLabel={label}
      appearance="dark"
      onChange={(event) => {
        const chosen = options[event.nativeEvent.selectedSegmentIndex];
        if (chosen !== undefined) {
          onChange(chosen.key);
        }
      }}
      selectedIndex={Math.max(
        0,
        options.findIndex((option) => option.key === value),
      )}
      values={options.map((option) => option.label)}
    />
  );
}
