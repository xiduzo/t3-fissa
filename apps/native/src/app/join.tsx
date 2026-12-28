import { Redirect, router, useLocalSearchParams } from "expo-router";
import * as fissa from "fissa-node";
import { useEffect, useState } from "react";
import { ActivityIndicator, StyleSheet, Text, View } from "react-native";
import { SafeAreaView } from "react-native-safe-area-context";

import { Button } from "@/components/Button";
import { act, reason, startNode } from "@/lib/party";
import { type Colors, space, useColors, useStyles } from "@/lib/theme";

/** Where an invite link lands: `com.fissa://join?invite=…`. */
export default function Join() {
  const { invite } = useLocalSearchParams<{ invite?: string }>();
  const styles = useStyles(themed);
  const color = useColors();
  const [state, setState] = useState<"joining" | "joined" | string>("joining");

  useEffect(() => {
    if (invite === undefined) {
      return;
    }
    startNode()
      .then(() => act(() => fissa.join(invite)))
      .then(() => setState("joined"))
      .catch((error: unknown) => setState(reason(error)));
  }, [invite]);

  if (invite === undefined) {
    return <Redirect href="/" />;
  }
  if (state === "joined") {
    return <Redirect href="/party" />;
  }
  return (
    <SafeAreaView style={styles.screen}>
      <View style={styles.body}>
        {state === "joining" ? (
          <ActivityIndicator color={color.text} />
        ) : (
          <>
            <Text style={styles.problem}>Could not join: {state}</Text>
            <Button title="Back" kind="quiet" onPress={() => router.replace("/")} />
          </>
        )}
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
    problem: { color: color.problem, fontSize: 17, lineHeight: 25 },
  });
