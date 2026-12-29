// "The day after": what the night was, once the party is over.

import { Redirect } from "expo-router";
import * as fissa from "fissa-node";
import { StyleSheet, View } from "react-native";

import { Button } from "@/components/Button";
import { EmptyState } from "@/components/EmptyState";
import { Column } from "@/components/host/Column";
import { WonTheRoom } from "@/components/host/WonTheRoom";
import { dayOf } from "@/components/host/words";
import { Screen } from "@/components/Screen";
import { Skeleton } from "@/components/Skeleton";
import { Text, Title } from "@/components/Text";
import { askThen } from "@/lib/ask";
import { partyName, timeOfDay } from "@/lib/format";
import { useParty } from "@/lib/party";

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
          <Button
            title="Close the recap"
            onPress={() =>
              void askThen(
                {
                  title: "Close the recap?",
                  body: "You leave this fissa, and its recap goes with it.",
                  yes: "Close the recap",
                  no: "Keep looking",
                },
                () => fissa.leave(true),
              )
            }
          />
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

            <WonTheRoom top={top} />
          </>
        )}
      </Column>
    </Screen>
  );
}

const styles = StyleSheet.create({
  head: { gap: 12, paddingTop: 16 },
  stats: { flexDirection: "row" },
  stat: { flex: 1, gap: 2 },
  number: { fontVariant: ["tabular-nums"] },
});
