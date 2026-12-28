import { Picker } from "@expo/ui";

import { Native } from "./Native";

interface Props {
  value: number;
  onChange: (value: number) => void;
  /** What is counted, for a screen reader: "Songs per person". */
  label: string;
  min: number;
  max: number;
  step?: number;
  /** How a value is shown. Default: the number, with a real minus sign. */
  format?: (value: number) => string;
  disabled?: boolean;
}

/** A number chosen from the platform's menu of the values from `min` to `max`. */
export function Stepper({
  value,
  onChange,
  label,
  min,
  max,
  step = 1,
  format = (count) => (count < 0 ? `−${-count}` : String(count)),
  disabled = false,
}: Props) {
  const values: number[] = [];
  for (let at = min; at <= max; at += step) {
    values.push(at);
  }
  return (
    <Native>
      <Picker accessibilityLabel={label} enabled={!disabled} onValueChange={onChange} selectedValue={value}>
        {values.map((each) => (
          <Picker.Item key={each} label={format(each)} value={each} />
        ))}
      </Picker>
    </Native>
  );
}
