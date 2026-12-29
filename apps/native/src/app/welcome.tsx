import { router } from "expo-router";
import { useState } from "react";
import { ActivityIndicator, Platform, View } from "react-native";

import { Banner } from "@/components/Banner";
import { Button } from "@/components/Button";
import { Legal } from "@/components/Legal";
import { Row } from "@/components/Row";
import { Screen } from "@/components/Screen";
import { Column } from "@/components/start/Column";
import { markWelcomed } from "@/components/start/welcomed";
import { Text, Title } from "@/components/Text";
import { reason, useParty } from "@/lib/party";
import { signIn } from "@/lib/spotify";
import { space, useColors } from "@/lib/theme";

/** The first launch: what Fissa asks of the member, each with its reason. */
export default function Welcome() {
  const party = useParty();
  const color = useColors();
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  const signedIn = party?.signedIn ?? false;

  const connect = async () => {
    setBusy(true);
    setProblem(null);
    try {
      await signIn(false);
    } catch (error) {
      setProblem(reason(error));
    } finally {
      setBusy(false);
    }
  };

  const onward = () => {
    markWelcomed();
    // Without Spotify the others in the room have no name for this member yet.
    const nameless =
      party !== null && (party.profile?.name ?? "") === "" && !party.signedIn;
    router.replace(nameless ? "/name" : "/");
  };

  return (
    <Screen
      scroll
      footer={
        <Column gap={space.s}>
          <Button
            disabled={busy}
            icon="radio"
            title="Allow nearby"
            onPress={onward}
          />
          <Button
            disabled={busy}
            kind="ghost"
            title="Not now"
            onPress={onward}
          />
          <Legal />
        </Column>
      }
    >
      <Column>
        <Title style={{ marginTop: space.l }}>
          Three quick yeses and the music finds you
        </Title>
        <View>
          <Row
            divider={false}
            hint={
              signedIn
                ? "Connected. Add songs you already love"
                : "Add songs you already love"
            }
            icon={signedIn ? "check" : "music"}
            iconKind={signedIn ? "filled" : "circle"}
            label="Connect Spotify"
            large
            onPress={
              signedIn || busy || party === null
                ? undefined
                : () => void connect()
            }
            right={
              busy ? (
                <ActivityIndicator
                  accessibilityLabel="Opening Spotify"
                  color={color.accent}
                />
              ) : undefined
            }
          />
          <Row
            divider={false}
            hint="See fissas in the room you're in"
            icon="wifi"
            iconKind="circle"
            label="Find people nearby"
            large
          />
          <Row
            dim
            divider={false}
            hint="Coming later: only when your song is up"
            icon="bell"
            iconKind="circle"
            label="Let us ping you"
            large
          />
        </View>
        <Text variant="small" tone="faint">
          {Platform.OS === "ios"
            ? `Your ${Platform.isPad ? "iPad" : "iPhone"} asks once if Fissa may find devices on your Wi-Fi. Say yes: Fissa can't find the room without it.`
            : "Fissa finds the room when your phone is on the same Wi-Fi as the fissa."}
        </Text>
        {problem !== null && (
          <Banner
            action={{ title: "Try again", onPress: () => void connect() }}
            body={problem}
            icon="alert-circle"
            kind="problem"
            title="Spotify didn't connect"
          />
        )}
      </Column>
    </Screen>
  );
}
