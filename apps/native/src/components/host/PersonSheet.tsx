import * as fissa from "fissa-node";
import { useState } from "react";
import { Pressable, ScrollView, StyleSheet, View } from "react-native";

import { Avatar } from "@/components/Avatar";
import { Button } from "@/components/Button";
import { Icon } from "@/components/Icon";
import { Row } from "@/components/Row";
import { Sheet } from "@/components/Sheet";
import { Text } from "@/components/Text";
import { personName, timeOfDay } from "@/lib/format";
import { useColors } from "@/lib/theme";

import { Problem } from "./Problem";
import { useAttempt } from "./useAttempt";
import { count, whatLeaves } from "./words";

/**
 * `pick`: choose who becomes the host. `menu`: what the host can do with
 * one person. `host` and `remove`: the question before it happens.
 */
export type Step = "pick" | "menu" | "host" | "remove";

interface Props {
  visible: boolean;
  onClose: () => void;
  members: readonly fissa.Person[];
  /** Where the sheet opens. Give it a new `key` each time it opens. */
  start: Step;
  /** Who it is about. Not needed for `pick`. */
  person: string | null;
}

/** What the host does with the people in the room: hand over, or remove someone. */
export function PersonSheet({ visible, onClose, members, start, person: first }: Props) {
  const color = useColors();
  const [step, setStep] = useState<Step>(start);
  // Kept as they were when chosen, so the sheet still reads right while it
  // closes on someone who was just removed.
  const [chosen, setChosen] = useState(() => members.find((member) => member.id === first));
  const { problem, busy, attempt } = useAttempt();

  const person = members.find((member) => member.id === chosen?.id) ?? chosen;
  const name = personName(person?.name ?? "");
  const songs = person?.tracks ?? 0;

  const run = async (action: () => Promise<unknown>) => {
    if (await attempt(action)) onClose();
  };

  if (step === "pick") {
    const others = members.filter((member) => member.here && !member.isMe);
    return (
      <Sheet
        body="They can skip and remove songs, change the rules and wrap up the night. All votes and songs stay."
        onClose={onClose}
        title="Who takes over?"
        tone="dark"
        visible={visible}
      >
        <ScrollView style={styles.list}>
          {others.map((member) => (
            <Pressable
              accessibilityLabel={`Make ${personName(member.name)} the host`}
              accessibilityRole="button"
              key={member.id}
              onPress={() => {
                setChosen(member);
                setStep("host");
              }}
              style={({ pressed }) => [styles.pick, pressed && styles.pressed]}
            >
              <Avatar name={personName(member.name)} size={40} uri={member.image} />
              <View style={styles.text}>
                <Text numberOfLines={1} variant="item">
                  {personName(member.name)}
                </Text>
                <Text tone="muted" variant="caption">
                  {count(member.tracks, "song")} in the queue
                </Text>
              </View>
              <Icon color={color.faint} name="chevron-right" size={16} />
            </Pressable>
          ))}
        </ScrollView>
        <Button kind="ghost" title="Stay the host" onPress={onClose} />
      </Sheet>
    );
  }

  // Nobody was chosen: there is nothing to ask.
  if (person === undefined) {
    return (
      <Sheet onClose={onClose} title="Nobody chosen" tone="dark" visible={visible}>
        <Button kind="ghost" title="Close" onPress={onClose} />
      </Sheet>
    );
  }

  if (step === "host") {
    return (
      <Sheet
        body={`${name} can skip and remove songs, change the rules and wrap up the night. You can't any more, unless ${name} hands it back. All votes and songs stay.`}
        onClose={onClose}
        title={`Make ${name} the host?`}
        visible={visible}
      >
        <Problem text={problem} />
        <Button busy={busy} title={`Make ${name} host`} onPress={() => void run(() => fissa.handOver(person.id))} />
        <Button disabled={busy} kind="ghost" title="Stay the host" onPress={onClose} />
      </Sheet>
    );
  }

  if (step === "remove") {
    return (
      <Sheet
        body={whatLeaves(songs)}
        onClose={onClose}
        title={`Remove ${name}?`}
        visible={visible}
      >
        <Problem text={problem} />
        <Button
          busy={busy}
          title={`Remove ${name}`}
          tone="problem"
          onPress={() => void run(() => fissa.remove(person.id))}
        />
        <Button disabled={busy} kind="ghost" title="Cancel" onPress={onClose} />
      </Sheet>
    );
  }

  return (
    <Sheet onClose={onClose} tone="dark" visible={visible}>
      <View style={styles.who}>
        <Avatar name={name} size={48} uri={person.image} />
        <View style={styles.text}>
          <Text accessibilityRole="header" numberOfLines={1} variant="subhead">
            {name}
          </Text>
          <Text tone="muted" variant="caption">
            {count(songs, "song")} in the queue ·{" "}
            {person.here ? `here since ${timeOfDay(person.joinedAtMs)}` : "went home"}
          </Text>
        </View>
      </View>
      <View>
        {person.here && (
          <Row
            hint="They can skip, remove songs and wrap up. All votes and songs stay."
            icon="award"
            iconKind="circle"
            label={`Make ${name} host`}
            large
            onPress={() => setStep("host")}
          />
        )}
        <Row
          divider={false}
          hint={whatLeaves(songs)}
          icon="user-x"
          iconKind="circle"
          label={`Remove ${name}`}
          large
          onPress={() => setStep("remove")}
        />
      </View>
      <Button kind="ghost" title="Close" onPress={onClose} />
    </Sheet>
  );
}

const styles = StyleSheet.create({
  list: { maxHeight: 320, flexGrow: 0 },
  pick: { flexDirection: "row", alignItems: "center", gap: 12, minHeight: 56, paddingVertical: 8 },
  who: { flexDirection: "row", alignItems: "center", gap: 12 },
  text: { flex: 1, gap: 2 },
  pressed: { opacity: 0.7 },
});
