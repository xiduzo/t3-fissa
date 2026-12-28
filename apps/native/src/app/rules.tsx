// The Settings tab: the room's rules, which only the host changes, and what
// each member decides for themselves: their name, Spotify, leaving.

import { Redirect, router } from "expo-router";
import * as fissa from "fissa-node";
import { useRef, useState } from "react";
import { StyleSheet, View } from "react-native";

import { Button } from "@/components/Button";
import { Column } from "@/components/host/Column";
import { LeaveSheet } from "@/components/host/LeaveSheet";
import { NameSheet } from "@/components/host/NameSheet";
import { Problem } from "@/components/host/Problem";
import { Section } from "@/components/host/Section";
import { useAttempt } from "@/components/host/useAttempt";
import { Row } from "@/components/Row";
import { Screen } from "@/components/Screen";
import { Sheet } from "@/components/Sheet";
import { Skeleton } from "@/components/Skeleton";
import { Stepper } from "@/components/Stepper";
import { type Tab, TabBar } from "@/components/TabBar";
import { Title } from "@/components/Text";
import { Toggle } from "@/components/Toggle";
import { partyName, personName } from "@/lib/format";
import { useParty } from "@/lib/party";
import { signIn, signOut } from "@/lib/spotify";

/** How often a duel comes when the host turns duels on. */
const DUEL_EVERY = 6;

/** Leaves this tab for another one. The tabs swap, they do not stack. */
function go(tab: Tab) {
  if (tab === "queue") router.replace("/party");
  if (tab === "people") router.replace("/people");
}

/** A number as the stepper shows it, with a real minus sign. */
function plain(value: number): string {
  return value < 0 ? `−${-value}` : String(value);
}

export default function RulesScreen() {
  const party = useParty();
  // What the host just chose, shown until the node has it.
  const [draft, setDraft] = useState<fissa.Rules | null>(null);
  const sent = useRef(0);
  const { problem, busy, attempt } = useAttempt();
  const [sheet, setSheet] = useState<"name" | "leave" | "spotify" | null>(null);
  // Counts openings, so the name and leave sheets start fresh each time.
  const [opened, setOpened] = useState(0);

  if (party === null) {
    return (
      <Screen>
        <Column>
          <Title>Room rules</Title>
          <Skeleton height={120} radius={20} />
          <Skeleton height={240} radius={20} />
        </Column>
      </Screen>
    );
  }
  if (party.invite === null) return <Redirect href="/" />;
  if (party.over) return <Redirect href="/recap" />;

  const rules = draft ?? party.rules;
  const host = personName(party.host?.name ?? "");
  const here = party.members.filter((member) => member.here).length;
  const player = party.members.find((member) => member.id === party.player);
  const playsOn = party.iAmThePlayer
    ? "This device"
    : player === undefined
      ? "Nowhere yet"
      : `${personName(player.name)}'s device`;

  const show = (which: "name" | "leave" | "spotify") => {
    setOpened(opened + 1);
    setSheet(which);
  };

  /** Sends the whole rules with one thing changed. */
  const change = (patch: Partial<fissa.Rules>) => {
    if (rules === null) return;
    const next = { ...rules, ...patch };
    setDraft(next);
    sent.current += 1;
    const mine = sent.current;
    void attempt(() => fissa.setRules(next)).then(() => {
      // A later change is still on its way: keep showing that one.
      if (sent.current === mine) setDraft(null);
    });
  };

  return (
    <Screen
      footer={<TabBar active="settings" onAdd={() => router.push("/add")} onSelect={go} people={here} />}
      scroll
    >
      <Column>
        <Title>Room rules</Title>
        <Problem text={problem} />

        <Section label="The room">
          <Row
            icon="edit-2"
            label="Name"
            onPress={party.isHost && party.rules !== null ? () => show("name") : undefined}
            value={partyName(party)}
          />
          <Row
            hint={`Host: ${party.isHost ? "you" : host}`}
            icon="speaker"
            label="Plays on"
            onPress={party.isHost || party.signedIn ? () => router.push("/speaker") : undefined}
            value={playsOn}
          />
          <Row divider={false} icon="user-plus" label="Invite people" onPress={() => router.push("/invite")} />
        </Section>

        {rules === null ? (
          // A guest sees the rules once the host's have arrived.
          <Section label="The queue" note="Getting the room's rules.">
            <View style={styles.loading}>
              <Skeleton height={20} width="70%" />
              <Skeleton height={20} width="55%" />
            </View>
          </Section>
        ) : party.isHost ? (
          <Section label="The queue">
            <Row
              hint={rules.spotsPerHour === 0 ? "no limit" : "every hour"}
              icon="music"
              label="Songs per person"
              right={
                <Stepper
                  format={(value) => (value === 0 ? "∞" : String(value))}
                  label="Songs per person every hour"
                  max={20}
                  min={0}
                  onChange={(spotsPerHour) => change({ spotsPerHour })}
                  value={rules.spotsPerHour}
                />
              }
            />
            <Row
              hint={rules.skipAt === 0 ? "never" : "votes down"}
              icon="skip-forward"
              label="Skip a song at"
              right={
                <Stepper
                  format={(value) => (value === 0 ? "Off" : plain(value))}
                  label="Skip a song at this many votes down"
                  max={0}
                  min={-10}
                  onChange={(skipAt) => change({ skipAt })}
                  value={rules.skipAt}
                />
              }
            />
            <Row
              hint={rules.duelEvery === null ? "off" : `every ${rules.duelEvery} songs`}
              icon="zap"
              label="Song duels"
              right={
                <Toggle
                  label="Song duels"
                  onChange={(on) => change({ duelEvery: on ? DUEL_EVERY : null })}
                  value={rules.duelEvery !== null}
                />
              }
            />
            <Row
              divider={false}
              icon="alert-circle"
              label="Explicit songs"
              right={
                <Toggle label="Explicit songs" onChange={(explicit) => change({ explicit })} value={rules.explicit} />
              }
            />
          </Section>
        ) : (
          <Section label="The queue" note={`Only the host changes these. Tonight that is ${host}.`}>
            <Row
              hint={rules.spotsPerHour === 0 ? "no limit" : "every hour"}
              icon="music"
              label="Songs per person"
              value={rules.spotsPerHour === 0 ? "No limit" : String(rules.spotsPerHour)}
            />
            <Row
              hint={rules.skipAt === 0 ? "never" : "votes down"}
              icon="skip-forward"
              label="Skip a song at"
              value={rules.skipAt === 0 ? "Off" : plain(rules.skipAt)}
            />
            <Row
              hint={rules.duelEvery === null ? "off" : `every ${rules.duelEvery} songs`}
              icon="zap"
              label="Song duels"
              value={rules.duelEvery === null ? "Off" : "On"}
            />
            <Row
              divider={false}
              icon="alert-circle"
              label="Explicit songs"
              value={rules.explicit ? "Allowed" : "Kept out"}
            />
          </Section>
        )}

        <Section label="You">
          <Row
            icon="user"
            label="Your name"
            onPress={() => router.push("/name")}
            value={party.profile === null ? "Not set" : personName(party.profile.name)}
          />
          <Row
            divider={false}
            hint={
              party.iAmThePlayer
                ? "The music plays from this device"
                : party.signedIn
                  ? "You can search for songs"
                  : "Sign in to search for songs"
            }
            icon="headphones"
            label="Spotify"
            onPress={party.signedIn ? () => show("spotify") : () => void attempt(() => signIn(false))}
            value={party.signedIn ? "Signed in" : "Sign in"}
          />
        </Section>

        {party.isHost && (
          <Button
            icon="moon"
            kind="outline"
            title={party.ending === null ? "Wrap up the night" : "See how the night ends"}
            onPress={() => router.push("/wrap-up")}
          />
        )}
        <Button icon="log-out" kind="ghost" title="Leave fissa" tone="problem" onPress={() => show("leave")} />
      </Column>

      {party.rules !== null && (
        <NameSheet
          key={`name-${opened}`}
          onClose={() => setSheet(null)}
          rules={party.rules}
          unnamed={partyName({ name: "", host: party.host })}
          visible={sheet === "name"}
        />
      )}
      <LeaveSheet
        key={`leave-${opened}`}
        onClose={() => setSheet(null)}
        onHandOverFirst={() => {
          setSheet(null);
          router.replace("/people");
        }}
        party={party}
        visible={sheet === "leave"}
      />
      <Sheet
        body={
          party.iAmThePlayer
            ? "The music plays from this device. It stops when you sign out."
            : "You stay in the room and can still vote. To search for songs you sign in again."
        }
        onClose={() => setSheet(null)}
        title="Sign out of Spotify?"
        visible={sheet === "spotify"}
      >
        <Button
          busy={busy}
          title="Sign out"
          onPress={() => void attempt(signOut).then(() => setSheet(null))}
        />
        <Button disabled={busy} kind="ghost" title="Stay signed in" onPress={() => setSheet(null)} />
      </Sheet>
    </Screen>
  );
}

const styles = StyleSheet.create({
  loading: { gap: 12, paddingVertical: 12 },
});
