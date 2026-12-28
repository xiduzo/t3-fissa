import * as fissa from "fissa-node";
import { useState } from "react";
import { StyleSheet, View } from "react-native";

import { Button } from "@/components/Button";
import { Row } from "@/components/Row";
import { Sheet } from "@/components/Sheet";
import { Text } from "@/components/Text";
import { Toggle } from "@/components/Toggle";
import { radius, useColors } from "@/lib/theme";

import { Problem } from "./Problem";
import { useAttempt } from "./useAttempt";

interface Props {
  visible: boolean;
  onClose: () => void;
  party: fissa.View;
  /** The host wants to hand over before they go. */
  onHandOverFirst: () => void;
}

/** What happens to this member's songs, said before they choose. */
function songsLine(songs: number, keep: boolean): string {
  if (songs === 0) return "The party goes on.";
  if (songs === 1) {
    return keep
      ? "The party goes on. Your song stays in the queue."
      : "The party goes on. Your song leaves the queue with you.";
  }
  return keep
    ? `The party goes on. Your ${songs} songs stay in the queue.`
    : `The party goes on. Your ${songs} songs leave the queue with you.`;
}

/** "Heading home?": asks before this member leaves the party. */
export function LeaveSheet({ visible, onClose, party, onHandOverFirst }: Props) {
  const color = useColors();
  const [keep, setKeep] = useState(true);
  const { problem, busy, attempt } = useAttempt();

  const songs = party.queue.filter((waiting) => waiting.addedByMe).length;
  const others = party.members.some((member) => member.here && !member.isMe);

  return (
    <Sheet body={songsLine(songs, keep)} onClose={onClose} title="Heading home?" visible={visible}>
      {songs > 0 && (
        <Row
          divider={false}
          label="Leave my songs in the queue"
          right={<Toggle label="Leave my songs in the queue" onChange={setKeep} value={keep} />}
        />
      )}
      {party.isHost && (
        <View style={[styles.note, { backgroundColor: color.lineOnLight }]}>
          <Text variant="strong">You're the host</Text>
          <Text tone="muted" variant="small">
            {others
              ? "If you leave without handing over, the room has no host: nobody can skip or remove songs, change the rules or wrap up the night."
              : "You're the only one here. When you leave, the room has no host: whoever walks in can't skip or remove songs, change the rules or wrap up the night."}
          </Text>
          {others && <Button disabled={busy} size="small" title="Make someone host first" onPress={onHandOverFirst} />}
        </View>
      )}
      {party.iAmThePlayer && (
        <Text tone="muted" variant="small">
          The music plays from this device, so it stops until someone else plays it.
        </Text>
      )}
      <Problem text={problem} />
      <Button
        busy={busy}
        title="Leave fissa"
        onPress={() => void attempt(() => fissa.leave(keep)).then((left) => left && onClose())}
      />
      <Button disabled={busy} kind="ghost" title="Stay a bit longer" onPress={onClose} />
    </Sheet>
  );
}

const styles = StyleSheet.create({
  note: { borderRadius: radius.l, padding: 14, gap: 8 },
});
