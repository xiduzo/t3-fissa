import type { IconName } from "./Icon";

export interface ButtonProps {
  title: string;
  onPress: () => void;
  /**
   * `primary`: the one main action, a filled pill. `outline`: a second
   * choice of equal weight. `quiet`: a soft filled pill. `ghost`: text only.
   */
  kind?: "primary" | "outline" | "quiet" | "ghost";
  /** `large` fills the width. `small` is as wide as its text. */
  size?: "large" | "small";
  /** `problem` is for a destructive or urgent action. */
  tone?: "accent" | "problem";
  icon?: IconName;
  busy?: boolean;
  disabled?: boolean;
  /** What it does, for a screen reader, when the title alone does not say: "Add Borrowed Bicycle". */
  label?: string;
}
