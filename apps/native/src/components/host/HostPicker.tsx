import type { Person } from "fissa-node";
import { Pressable, ScrollView, StyleSheet, View } from "react-native";

import { Avatar } from "@/components/Avatar";
import { Button } from "@/components/Button";
import { Icon } from "@/components/Icon";
import { Sheet } from "@/components/Sheet";
import { Text } from "@/components/Text";
import { personName } from "@/lib/format";
import { useColors } from "@/lib/theme";

import { askHandOver } from "./asks";
import { count } from "./words";

interface Props {
  visible: boolean;
  onClose: () => void;
  members: readonly Person[];
}

/** "Who takes over?": the host picks who becomes the host. The alert after it asks once more. */
export function HostPicker({ visible, onClose, members }: Props) {
  const color = useColors();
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
              onClose();
              void askHandOver(member);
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

const styles = StyleSheet.create({
  list: { maxHeight: 320, flexGrow: 0 },
  pick: { flexDirection: "row", alignItems: "center", gap: 12, minHeight: 56, paddingVertical: 8 },
  text: { flex: 1, gap: 2 },
  pressed: { opacity: 0.7 },
});
