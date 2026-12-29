// The Settings tab: the room's rules, which only the host changes, and what
// each member decides for themselves: their name, Spotify, leaving. Signing
// out of Spotify here is how a member disconnects their account, and the
// terms of use and the privacy policy are linked here: Spotify's Developer
// Terms ask for all three.

import { FieldGroup, Host, ListItem, Text as NativeText, RNHostView, Switch } from "@expo/ui";
import { Redirect, router } from "expo-router";
import * as fissa from "fissa-node";
import { type ReactElement, useRef, useState } from "react";
import { Platform, StyleSheet, View } from "react-native";

import { clearList, rowFill } from "@/components/formLook";
import { Glyph } from "@/components/Glyph";
import { Column } from "@/components/host/Column";
import { LeaveSheet } from "@/components/host/LeaveSheet";
import { NameSheet } from "@/components/host/NameSheet";
import { Problem } from "@/components/host/Problem";
import { useAttempt } from "@/components/host/useAttempt";
import type { IconName } from "@/components/Icon";
import { Screen } from "@/components/Screen";
import { Skeleton } from "@/components/Skeleton";
import { Stepper } from "@/components/Stepper";
import { Title } from "@/components/Text";
import { askThen } from "@/lib/ask";
import { partyName, personName } from "@/lib/format";
import { useParty } from "@/lib/party";
import { openPage, privacyPage, termsPage } from "@/lib/site";
import { signIn, signOut } from "@/lib/spotify";
import { space, useColors } from "@/lib/theme";

/** How often a duel comes when the host turns duels on. */
const DUEL_EVERY = 6;

/** A number as the menu shows it, with a real minus sign. */
function plain(value: number): string {
  return value < 0 ? `−${-value}` : String(value);
}

export default function RulesScreen() {
  const party = useParty();
  const color = useColors();
  // What the host just chose, shown until the node has it.
  const [draft, setDraft] = useState<fissa.Rules | null>(null);
  const sent = useRef(0);
  const { problem, attempt } = useAttempt();
  const [sheet, setSheet] = useState<"name" | "leave" | null>(null);
  // Counts openings, so the name and leave sheets start fresh each time.
  const [opened, setOpened] = useState(0);

  if (party === null) {
    return (
      <Screen tabbed>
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

  const show = (which: "name" | "leave") => {
    setOpened(opened + 1);
    setSheet(which);
  };

  const leaveSpotify = () =>
    void askThen(
      {
        title: "Sign out of Spotify?",
        body: party.iAmThePlayer
          ? "The music plays from this device. It stops when you sign out. Fissa forgets the sign-in, your Spotify picture, and your name if it came from Spotify."
          : "Fissa forgets the sign-in, your Spotify picture, and your name if it came from Spotify. You stay in the room and can still vote. To search for songs you sign in again.",
        yes: "Sign out",
        no: "Stay signed in",
        destructive: party.iAmThePlayer,
      },
      signOut,
    );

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

  const icon = (name: IconName) => <Glyph color={color.accent} name={name} />;
  const value = (text: string) => <NativeText textStyle={{ color: color.muted }}>{text}</NativeText>;
  const row = rowFill(color.raised);
  // A React Native control at the end of a row. iOS hosts it by itself.
  const control = (node: ReactElement) =>
    Platform.OS === "android" ? <RNHostView matchContents>{node}</RNHostView> : node;

  return (
    <Screen padded={false} tabbed>
      <View style={styles.head}>
        <Title>Room rules</Title>
        <Problem text={problem} />
      </View>
      {/* The platform's own settings list: a SwiftUI form, a Material list. */}
      <Host colorScheme="dark" seedColor={color.accent} style={styles.fill}>
        <FieldGroup modifiers={clearList} style={{ backgroundColor: color.background }}>
          <FieldGroup.Section title="The room">
            <ListItem
              leading={icon("edit-2")}
              modifiers={row}
              onPress={party.isHost && party.rules !== null ? () => show("name") : undefined}
              trailing={value(partyName(party))}
            >
              Name
            </ListItem>
            <ListItem
              leading={icon("speaker")}
              modifiers={row}
              onPress={party.isHost || party.signedIn ? () => router.push("/speaker") : undefined}
              supportingText={`Host: ${party.isHost ? "you" : host}`}
              trailing={value(playsOn)}
            >
              Plays on
            </ListItem>
            <ListItem leading={icon("user-plus")} modifiers={row} onPress={() => router.push("/invite")}>
              Invite people
            </ListItem>
          </FieldGroup.Section>

          {rules === null ? (
            // A guest sees the rules once the host's have arrived.
            <FieldGroup.Section title="The queue">
              <ListItem leading={icon("music")} modifiers={row}>
                Getting the room's rules
              </ListItem>
            </FieldGroup.Section>
          ) : (
            <FieldGroup.Section title="The queue">
              <ListItem
                leading={icon("music")}
                modifiers={row}
                supportingText={rules.spotsPerHour === 0 ? "no limit" : "every hour"}
                trailing={
                  party.isHost ? (
                    control(
                      <Stepper
                        format={(each) => (each === 0 ? "∞" : String(each))}
                        label="Songs per person every hour"
                        max={20}
                        min={0}
                        onChange={(spotsPerHour) => change({ spotsPerHour })}
                        value={rules.spotsPerHour}
                      />,
                    )
                  ) : (
                    value(rules.spotsPerHour === 0 ? "No limit" : String(rules.spotsPerHour))
                  )
                }
              >
                Songs per person
              </ListItem>
              <ListItem
                leading={icon("skip-forward")}
                modifiers={row}
                supportingText={rules.skipAt === 0 ? "never" : "votes down"}
                trailing={
                  party.isHost ? (
                    control(
                      <Stepper
                        format={(each) => (each === 0 ? "Off" : plain(each))}
                        label="Skip a song at this many votes down"
                        max={0}
                        min={-10}
                        onChange={(skipAt) => change({ skipAt })}
                        value={rules.skipAt}
                      />,
                    )
                  ) : (
                    value(rules.skipAt === 0 ? "Off" : plain(rules.skipAt))
                  )
                }
              >
                Skip a song at
              </ListItem>
              <ListItem
                leading={icon("zap")}
                modifiers={row}
                supportingText={rules.duelEvery === null ? "off" : `every ${rules.duelEvery} songs`}
                trailing={
                  party.isHost ? (
                    <Switch
                      onValueChange={(on) => change({ duelEvery: on ? DUEL_EVERY : null })}
                      value={rules.duelEvery !== null}
                    />
                  ) : (
                    value(rules.duelEvery === null ? "Off" : "On")
                  )
                }
              >
                Song duels
              </ListItem>
              <ListItem
                leading={icon("alert-circle")}
                modifiers={row}
                trailing={
                  party.isHost ? (
                    <Switch onValueChange={(explicit) => change({ explicit })} value={rules.explicit} />
                  ) : (
                    value(rules.explicit ? "Allowed" : "Kept out")
                  )
                }
              >
                Explicit songs
              </ListItem>
              {!party.isHost && (
                <FieldGroup.SectionFooter>
                  <NativeText textStyle={{ color: color.faint, fontSize: 13 }}>
                    {`Only the host changes these. Tonight that is ${host}.`}
                  </NativeText>
                </FieldGroup.SectionFooter>
              )}
            </FieldGroup.Section>
          )}

          <FieldGroup.Section title="You">
            <ListItem
              leading={icon("user")}
              modifiers={row}
              onPress={() => router.push("/name")}
              trailing={value((party.profile?.name ?? "") === "" ? "Not set" : (party.profile?.name ?? ""))}
            >
              Your name
            </ListItem>
            <ListItem
              leading={icon("headphones")}
              modifiers={row}
              onPress={party.signedIn ? leaveSpotify : () => void attempt(() => signIn(false))}
              supportingText={
                party.iAmThePlayer
                  ? "The music plays from this device"
                  : party.signedIn
                    ? "You can search for songs"
                    : "Sign in to search for songs"
              }
              trailing={value(party.signedIn ? "Signed in" : "Sign in")}
            >
              Spotify
            </ListItem>
          </FieldGroup.Section>

          <FieldGroup.Section title="About Fissa">
            <ListItem leading={icon("external-link")} modifiers={row} onPress={() => openPage(termsPage)}>
              Terms of use
            </ListItem>
            <ListItem leading={icon("external-link")} modifiers={row} onPress={() => openPage(privacyPage)}>
              Privacy policy
            </ListItem>
          </FieldGroup.Section>

          <FieldGroup.Section>
            {party.isHost && (
              <ListItem leading={icon("moon")} modifiers={row} onPress={() => router.push("/wrap-up")}>
                {party.ending === null ? "Wrap up the night" : "See how the night ends"}
              </ListItem>
            )}
            <ListItem
              leading={<Glyph color={color.problem} name="log-out" />}
              modifiers={row}
              onPress={() => show("leave")}
            >
              <NativeText textStyle={{ color: color.problem }}>Leave fissa</NativeText>
            </ListItem>
          </FieldGroup.Section>
        </FieldGroup>
      </Host>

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
          router.push("/people");
        }}
        party={party}
        visible={sheet === "leave"}
      />
    </Screen>
  );
}

const styles = StyleSheet.create({
  head: { paddingHorizontal: space.l, gap: space.s },
  fill: { flex: 1 },
});
