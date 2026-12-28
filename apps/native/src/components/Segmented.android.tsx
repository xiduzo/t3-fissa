import { SegmentedButton, SingleChoiceSegmentedButtonRow, Text } from "@expo/ui/jetpack-compose";

import { Native } from "./Native";

interface Props<Key extends string> {
  options: readonly { key: Key; label: string }[];
  value: Key;
  onChange: (key: Key) => void;
  /** What is chosen, for a screen reader: "Where the songs come from". */
  label?: string;
}

/** Material's segmented buttons, in the party's colour. */
export function Segmented<Key extends string>({ options, value, onChange, label }: Props<Key>) {
  return (
    <Native label={label} wide>
      <SingleChoiceSegmentedButtonRow>
        {options.map((option) => (
          <SegmentedButton key={option.key} onClick={() => onChange(option.key)} selected={option.key === value}>
            <SegmentedButton.Label>
              <Text>{option.label}</Text>
            </SegmentedButton.Label>
          </SegmentedButton>
        ))}
      </SingleChoiceSegmentedButtonRow>
    </Native>
  );
}
