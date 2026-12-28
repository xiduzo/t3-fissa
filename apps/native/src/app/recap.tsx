// "The day after": what the night was, once the party is over.

import { Redirect } from "expo-router";
import * as fissa from "fissa-node";
import { useState } from "react";
import { StyleSheet, View } from "react-native";

import { Button } from "@/components/Button";
import { Cover } from "@/components/Cover";
import { EmptyState } from "@/components/EmptyState";
import { Column } from "@/components/host/Column";
import { Problem } from "@/components/host/Problem";
import { useAttempt } from "@/components/host/useAttempt";
import { dayOf, signed } from "@/components/host/words";
import { Badge } from "@/components/Pill";
import { Screen } from "@/components/Screen";
import { Sheet } from "@/components/Sheet";
import { Skeleton } from "@/components/Skeleton";
import { Text, Title } from "@/components/Text";
import { partyName, personName, timeOfDay } from "@/lib/format";
import { useParty } from "@/lib/party";
import { font } from "@/lib/theme";

/** How many of the night's best songs the recap lists. */
const TOP = 10;

function Stat({ amount, one, many }: { amount: number; one: string; many: string }) {
  return (
    <View accessible accessibilityLabel={`${amount} ${amount === 1 ? one : many}`} style={styles.stat}>
      <Text variant="display" style={styles.number}>
        {amount}
      </Text>
      <Text tone="muted" variant="small">
        {amount === 1 ? one : many}
      </Text>
    </View>
  );
}

export default function RecapScreen() {
  const party = useParty();
  const [asking, setAsking] = useState(false);
  const { problem, busy, attempt } = useAttempt();

  if (party === null) {
    return (
      <Screen>
        <Column>
          <Skeleton height={13} width="45%" />
          <Skeleton height={34} width="70%" />
          <Skeleton height={56} radius={16} />
          <Skeleton height={80} radius={16} />
          <Skeleton height={80} radius={16} />
        </Column>
      </Screen>
    );
  }
  if (party.invite === null) return <Redirect href="/" />;
  if (!party.over) return <Redirect href="/party" />;

  const { recap } = party;
  // The first hello is the host's, when they started the party.
  const started = party.members.length > 0 ? Math.min(...party.members.map((member) => member.joinedAtMs)) : null;
  const top = recap.top.slice(0, TOP);

  return (
    <Screen
      footer={
        <Column>
          <Button title="Close the recap" onPress={() => setAsking(true)} />
        </Column>
      }
      scroll
    >
      <Column>
        <View style={styles.head}>
          {started !== null && (
            <Text tone="accent" variant="overline">
              {dayOf(started)} · from {timeOfDay(started)}
            </Text>
          )}
          <Title>{partyName(party)}</Title>
        </View>

        {recap.tracks === 0 ? (
          <EmptyState
            body="The night ended before a song played. Next time, add the first one yourself."
            boxed
            icon="moon"
            title="The room stayed quiet"
          />
        ) : (
          <>
            <View style={styles.stats}>
              <Stat amount={recap.tracks} many="songs" one="song" />
              <Stat amount={recap.people} many="people" one="person" />
              <Stat amount={recap.votes} many="votes" one="vote" />
            </View>

            {top.length > 0 && (
              <View style={styles.list}>
                <Text accessibilityRole="header" variant="heading" style={styles.regular}>
                  Won the room
                </Text>
                {top.map(({ track, score, addedByName }) => (
                  <View
                    accessible
                    accessibilityLabel={`${track.name} by ${track.artists.join(", ")}, ${signed(score)} votes, added by ${personName(addedByName)}`}
                    key={track.id}
                    style={styles.song}
                  >
                    <Cover size={80} uri={track.image} />
                    <View style={styles.text}>
                      <Text numberOfLines={1} variant="subhead">
                        {track.name}
                      </Text>
                      <Text numberOfLines={1} tone="muted" variant="small">
                        {track.artists.join(", ")}
                      </Text>
                      <View style={styles.by}>
                        <Badge value={signed(score)} />
                        <Text numberOfLines={1} tone="muted" variant="small" style={styles.fill}>
                          by {personName(addedByName)}
                        </Text>
                      </View>
                    </View>
                  </View>
                ))}
              </View>
            )}
          </>
        )}
      </Column>

      <Sheet
        body="You leave this fissa, and its recap goes with it."
        onClose={() => setAsking(false)}
        title="Close the recap?"
        visible={asking}
      >
        <Problem text={problem} />
        <Button busy={busy} title="Close the recap" onPress={() => void attempt(() => fissa.leave(true))} />
        <Button disabled={busy} kind="ghost" title="Keep looking" onPress={() => setAsking(false)} />
      </Sheet>
    </Screen>
  );
}

const styles = StyleSheet.create({
  head: { gap: 12, paddingTop: 16 },
  stats: { flexDirection: "row" },
  stat: { flex: 1, gap: 2 },
  number: { fontVariant: ["tabular-nums"] },
  list: { gap: 14 },
  song: { flexDirection: "row", alignItems: "center", gap: 16 },
  text: { flex: 1, gap: 6 },
  by: { flexDirection: "row", alignItems: "center", gap: 8 },
  fill: { flex: 1 },
  regular: { fontFamily: font.regular },
});
