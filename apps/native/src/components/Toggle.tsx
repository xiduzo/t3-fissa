import { Switch } from "@expo/ui";

import { Native } from "./Native";

interface Props {
  value: boolean;
  onChange: (value: boolean) => void;
  /** What it switches, for a screen reader. */
  label: string;
  disabled?: boolean;
}

/** The platform's on/off switch. */
export function Toggle({ value, onChange, label, disabled = false }: Props) {
  return (
    <Native label={label}>
      <Switch disabled={disabled} onValueChange={onChange} value={value} />
    </Native>
  );
}
