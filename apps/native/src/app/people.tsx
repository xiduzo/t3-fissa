// Who the host is and who is in the room, opened from the faces above the
// queue. The host hands over or removes someone from here.

import { Redirect, router } from "expo-router";
import type { Person } from "fissa-node";
import { useState } from "react";
import { StyleSheet, useWindowDimensions, View } from "react-native";

import { EmptyState } from "@/components/EmptyState";
import { HostCard } from "@/components/host/HostCard";
import { HostPicker } from "@/components/host/HostPicker";
import { PersonTile } from "@/components/host/PersonTile";
import { count } from "@/components/host/words";
import { Screen } from "@/components/Screen";
import { Skeleton } from "@/components/Skeleton";
import { Text, Title } from "@/components/Text";
import { useNow } from "@/lib/format";
import { useParty } from "@/lib/party";
import { font, WIDE } from "@/lib/theme";

export default function People() {
  const party = useParty();
  const now = useNow(30_000);
  const { width } = useWindowDimensions();
  const [picking, setPicking] = useState(false);

  if (party === null) {
    return (
      <Screen headed>
        <Title>Who's here</Title>
        <Skeleton height={260} radius={24} />
        <Skeleton height={20} width="50%" />
        <Skeleton height={96} radius={20} />
      </Screen>
    );
  }
  if (party.invite === null) return <Redirect href="/" />;
  if (party.over) return <Redirect href="/recap" />;

  const here = party.members.filter((member) => member.here);
  const gone = party.members.filter((member) => !member.here);
  const columns = width >= WIDE ? 6 : 3;

  const tile = (person: Person) => (
    <PersonTile
      columns={columns}
      key={person.id}
      now={now}
      hosted={party.isHost && !person.isMe}
      person={person}
    />
  );

  return (
    <Screen headed scroll>
      <Title>Who's here</Title>
      <HostCard
        canHandOver={here.some((member) => !member.isMe)}
        onHandOver={() => setPicking(true)}
        party={party}
      />

      <View style={styles.section}>
        <View style={styles.head}>
          <Text accessibilityRole="header" variant="heading" style={styles.regular}>
            Dancing along
          </Text>
          <Text tone="muted" variant="small">
            {count(here.length, "person", "people")}
          </Text>
        </View>
        {here.length === 0 ? (
          // The view comes before the first hello has been read back.
          <EmptyState boxed icon="users" title="Nobody yet" body="Faces show up here as people walk in." />
        ) : (
          <View style={styles.grid}>{here.map(tile)}</View>
        )}
        {party.isHost && here.length > 1 && (
          <Text tone="faint" variant="caption">
            Tap someone to make them the host or to remove them.
          </Text>
        )}
        {here.length === 1 && here[0]?.isMe === true && (
          <EmptyState
            action={{ title: "Invite people", icon: "user-plus", onPress: () => router.push("/invite") }}
            body="Share the invite and they show up here."
            boxed
            icon="user-plus"
            title="Only you so far"
          />
        )}
      </View>

      {gone.length > 0 && (
        <View style={styles.section}>
          <View style={styles.head}>
            <Text accessibilityRole="header" variant="heading" style={styles.regular}>
              Went home
            </Text>
            <Text tone="muted" variant="small">
              {count(gone.length, "person", "people")}
            </Text>
          </View>
          <View style={styles.grid}>{gone.map(tile)}</View>
        </View>
      )}

      <HostPicker members={party.members} onClose={() => setPicking(false)} visible={picking} />
    </Screen>
  );
}

const styles = StyleSheet.create({
  section: { gap: 12 },
  head: { flexDirection: "row", alignItems: "baseline", justifyContent: "space-between", gap: 12 },
  grid: { flexDirection: "row", flexWrap: "wrap" },
  regular: { fontFamily: font.regular },
});
