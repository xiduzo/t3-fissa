import { Redirect } from "expo-router";
import * as fissa from "fissa-node";
import { useEffect, useState } from "react";
import { ActivityIndicator, StyleSheet, Text, TextInput, View } from "react-native";
import { SafeAreaView } from "react-native-safe-area-context";

import { Button } from "@/components/Button";
import { act, reason, startNode, useParty } from "@/lib/party";
import { playHere } from "@/lib/spotify";
import { type Colors, space, useColors, useStyles } from "@/lib/theme";

export default function Home() {
  const party = useParty();
  const styles = useStyles(themed);
  const color = useColors();
  const [problem, setProblem] = useState<string | null>(null);
  const [busy, setBusy] = useState<"host" | "join" | null>(null);
  const [invite, setInvite] = useState("");

  useEffect(() => {
    startNode().catch((error: unknown) => setProblem(reason(error)));
  }, []);

  if (party === null) {
    return (
      <SafeAreaView style={styles.screen}>
        <View style={styles.body}>
          <Text style={styles.title}>Fissa</Text>
          {problem === null ? (
            <ActivityIndicator color={color.text} />
          ) : (
            <Text style={styles.problem}>{problem}</Text>
          )}
        </View>
      </SafeAreaView>
    );
  }
  if (party.invite !== null) {
    return <Redirect href="/party" />;
  }

  const run = async (what: "host" | "join", action: () => Promise<unknown>) => {
    setBusy(what);
    setProblem(null);
    try {
      await act(action);
    } catch (error) {
      setProblem(reason(error));
    } finally {
      setBusy(null);
    }
  };

  const host = () =>
    run("host", async () => {
      // The host's Spotify plays the music, so hosting starts with signing in.
      if (!(await playHere())) {
        return;
      }
      await fissa.host();
    });

  const join = () => run("join", () => fissa.join(invite));

  return (
    <SafeAreaView style={styles.screen}>
      <View style={styles.body}>
        <Text style={styles.title}>Fissa</Text>
        <Text style={styles.lead}>
          One queue for the whole party. Everyone adds tracks and votes, and the highest score
          plays next.
        </Text>

        <View style={styles.block}>
          <Button title="Host a Fissa" onPress={host} busy={busy === "host"} disabled={busy !== null} />
          <Text style={styles.hint}>
            {party.signedIn
              ? "Your Spotify plays the music. It needs Premium."
              : "You sign in to Spotify first. It needs Premium to play."}
          </Text>
        </View>

        <View style={styles.block}>
          <TextInput
            accessibilityLabel="Invite code"
            autoCapitalize="none"
            autoCorrect={false}
            onChangeText={setInvite}
            placeholder="Paste an invite code"
            placeholderTextColor={color.muted}
            style={styles.input}
            value={invite}
          />
          <Button
            title="Join"
            kind="quiet"
            onPress={join}
            busy={busy === "join"}
            disabled={busy !== null || invite.trim() === ""}
          />
        </View>

        {problem !== null && <Text style={styles.problem}>{problem}</Text>}
      </View>
    </SafeAreaView>
  );
}

const themed = (color: Colors) =>
  StyleSheet.create({
    screen: { flex: 1, backgroundColor: color.background },
    body: {
      flex: 1,
      justifyContent: "center",
      padding: space.l,
      gap: space.l,
      width: "100%",
      maxWidth: 480,
      alignSelf: "center",
    },
    title: { color: color.text, fontSize: 48, fontWeight: "800" },
    lead: { color: color.muted, fontSize: 17, lineHeight: 25 },
    block: { gap: space.s },
    hint: { color: color.muted, fontSize: 14 },
    input: {
      minHeight: 52,
      borderRadius: 14,
      paddingHorizontal: space.m,
      backgroundColor: color.surface,
      borderColor: color.line,
      borderWidth: 1,
      color: color.text,
      fontSize: 16,
    },
    problem: { color: color.problem, fontSize: 15, lineHeight: 22 },
  });
