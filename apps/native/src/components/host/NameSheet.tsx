import * as fissa from "fissa-node";
import { useState } from "react";
import { StyleSheet, TextInput } from "react-native";

import { Button } from "@/components/Button";
import { Sheet } from "@/components/Sheet";
import { radius, type, useColors } from "@/lib/theme";

import { Problem } from "./Problem";
import { useAttempt } from "./useAttempt";

/** As long as a name stays on one line of the party screen. */
const LONGEST = 40;

interface Props {
  visible: boolean;
  onClose: () => void;
  /** The rules as they are: the name is saved with the rest of them. */
  rules: fissa.Rules;
  /** What the room is called while it has no name: "Mila's fissa". */
  unnamed: string;
}

/** Where the host names the room. Give it a new `key` each time it opens. */
export function NameSheet({ visible, onClose, rules, unnamed }: Props) {
  const color = useColors();
  const [name, setName] = useState(rules.name);
  const { problem, busy, attempt } = useAttempt();

  const save = async () => {
    const next = name.trim();
    if (next === rules.name || (await attempt(() => fissa.setRules({ ...rules, name: next })))) {
      onClose();
    }
  };

  return (
    <Sheet
      body={`Everyone sees it at the top of the queue. Leave it empty to call it "${unnamed}".`}
      onClose={onClose}
      title="Name this room"
      visible={visible}
    >
      <TextInput
        accessibilityLabel="The room's name"
        autoCapitalize="sentences"
        autoFocus
        maxLength={LONGEST}
        onChangeText={setName}
        onSubmitEditing={() => void save()}
        placeholder={unnamed}
        placeholderTextColor={color.onLightMuted}
        returnKeyType="done"
        selectionColor={color.onLight}
        style={[styles.input, { backgroundColor: color.lineOnLight, color: color.onLight }]}
        value={name}
      />
      <Problem text={problem} />
      <Button busy={busy} title="Save the name" onPress={() => void save()} />
      <Button disabled={busy} kind="ghost" title="Keep it as it is" onPress={onClose} />
    </Sheet>
  );
}

const styles = StyleSheet.create({
  input: {
    ...type.body,
    lineHeight: undefined,
    height: 52,
    borderRadius: radius.m,
    paddingHorizontal: 16,
    paddingVertical: 0,
  },
});
