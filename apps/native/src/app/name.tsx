import { router, useLocalSearchParams } from "expo-router";
import * as fissa from "fissa-node";
import { useEffect, useState } from "react";
import { KeyboardAvoidingView, Platform, StyleSheet, View } from "react-native";

import { Banner } from "@/components/Banner";
import { Button } from "@/components/Button";
import { Card } from "@/components/Card";
import { Icon } from "@/components/Icon";
import { Legal } from "@/components/Legal";
import { Row } from "@/components/Row";
import { Screen } from "@/components/Screen";
import { Busy } from "@/components/start/Busy";
import { Column } from "@/components/start/Column";
import { Field } from "@/components/start/Field";
import { goBack } from "@/components/start/navigate";
import { short } from "@/components/start/words";
import { Text, Title } from "@/components/Text";
import { act, reason, useParty } from "@/lib/party";
import { signIn, signOut, typedName } from "@/lib/spotify";
import { space, useColors } from "@/lib/theme";

/**
 * How the others see this member. A member without Spotify says their name
 * here; one with Spotify changes it here, or signs out.
 */
export default function Name() {
  const party = useParty();
  const { invite } = useLocalSearchParams<{ invite?: string }>();
  if (party === null) {
    return <Busy label="Starting Fissa" />;
  }
  return <NameForm party={party} invite={invite} />;
}

const works = ["Vote on every song", "See what plays now and what comes next"];
const needs = [
  { what: "Add songs", why: "needs Spotify" },
  { what: "Be the speaker", why: "needs Premium" },
];

function NameForm({
  party,
  invite,
}: {
  party: fissa.View;
  invite: string | undefined;
}) {
  const color = useColors();
  const kept = party.profile?.name ?? "";
  const [name, setName] = useState(kept);
  const [busy, setBusy] = useState<"save" | "spotify" | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const [account, setAccount] = useState<fissa.Account | null>(null);
  const signedIn = party.signedIn;
  const typed = name.trim();

  useEffect(() => {
    if (!signedIn) {
      return;
    }
    let live = true;
    fissa.account().then(
      (found) => {
        if (live) setAccount(found);
      },
      // The row then says only that Spotify is connected.
      () => undefined,
    );
    return () => {
      live = false;
    };
  }, [signedIn]);

  /** On to the fissa the member was joining, or back to where they came from. */
  const done = () => {
    if (invite !== undefined && invite !== "") {
      router.replace({ pathname: "/join", params: { invite } });
    } else {
      goBack();
    }
  };

  const save = async () => {
    if (typed === "" || busy !== null) {
      return;
    }
    setBusy("save");
    setProblem(null);
    try {
      await act(() => fissa.setProfile(typed, party.profile?.image ?? null));
      await typedName(typed);
      done();
    } catch (error) {
      setProblem(reason(error));
    } finally {
      setBusy(null);
    }
  };

  const connect = async () => {
    setBusy("spotify");
    setProblem(null);
    try {
      // The sign-in takes the member's name and picture from Spotify.
      if (await signIn(false)) {
        done();
      }
    } catch (error) {
      setProblem(reason(error));
    } finally {
      setBusy(null);
    }
  };

  const disconnect = async () => {
    setBusy("spotify");
    setProblem(null);
    try {
      await signOut();
      setAccount(null);
      // A name that came from Spotify went with the sign-in.
      if (name === kept) {
        setName(fissa.view().profile?.name ?? "");
      }
    } catch (error) {
      setProblem(reason(error));
    } finally {
      setBusy(null);
    }
  };

  const title = signedIn
    ? "Your name in the room"
    : "No Spotify Premium? You're still in.";
  const main =
    typed === ""
      ? "Say your name first"
      : kept === "" || invite !== undefined
        ? `Join as ${short(typed, 20)}`
        : "Save name";

  return (
    <KeyboardAvoidingView
      behavior={Platform.OS === "ios" ? "padding" : undefined}
      style={styles.fill}
    >
      <Screen headed
        scroll
        footer={
          <Column gap={space.s}>
            <Button
              busy={busy === "save"}
              disabled={typed === "" || busy !== null}
              title={main}
              onPress={() => void save()}
            />
            {signedIn ? (
              <Button
                busy={busy === "spotify"}
                disabled={busy !== null}
                kind="ghost"
                title="Sign out of Spotify"
                tone="problem"
                onPress={() => void disconnect()}
              />
            ) : (
              <Button
                busy={busy === "spotify"}
                disabled={busy !== null}
                kind="ghost"
                title="Connect Spotify instead"
                onPress={() => void connect()}
              />
            )}
            {/* A member who came by an invite link has not seen the welcome screen. */}
            {!signedIn && <Legal />}
          </Column>
        }
      >
        <Column>
          <Title>{title}</Title>

          {signedIn ? (
            <Card padding={space.m} gap={0}>
              <Row
                divider={false}
                hint={
                  account === null
                    ? "Search songs and add from your playlists"
                    : `${account.name === "" ? "Your account" : account.name}${premiumNote(account.premium)}`
                }
                icon="music"
                label="Spotify is connected"
              />
            </Card>
          ) : (
            <View style={styles.list}>
              {works.map((what) => (
                <View key={what} style={styles.line}>
                  <Icon name="check" size={16} color={color.ok} />
                  <Text style={styles.what}>{what}</Text>
                </View>
              ))}
              {needs.map(({ what, why }) => (
                <View
                  accessible
                  accessibilityLabel={`${what}: ${why}`}
                  key={what}
                  style={styles.line}
                >
                  <Icon name="x" size={16} color={color.faint} />
                  <Text tone="faint" style={styles.what}>
                    {what}
                  </Text>
                  <Text variant="caption" tone="faint">
                    {why}
                  </Text>
                </View>
              ))}
              <Text variant="small" tone="faint">
                A free Spotify account is enough to add songs.
              </Text>
            </View>
          )}

          <Field
            autoCapitalize="words"
            label="Your name"
            maxLength={40}
            onChangeText={setName}
            onSubmit={() => void save()}
            placeholder="What do your friends call you?"
            value={name}
          />

          {problem !== null && (
            <Banner
              body={problem}
              icon="alert-circle"
              kind="problem"
              title="That didn't work"
            />
          )}
        </Column>
      </Screen>
    </KeyboardAvoidingView>
  );
}

/** What the account can do, after its name. Nothing when Spotify did not say which kind it is. */
function premiumNote(premium: boolean | null): string {
  if (premium === null) return "";
  return premium ? " · Premium, can be the speaker" : " · not Premium, can't be the speaker";
}

const styles = StyleSheet.create({
  fill: { flex: 1 },
  list: { gap: 14 },
  line: { flexDirection: "row", alignItems: "center", gap: 12, minHeight: 20 },
  what: { flex: 1 },
});
