import { router } from "expo-router";
import { Share, StyleSheet, Text, View } from "react-native";
import { SafeAreaView } from "react-native-safe-area-context";

import { Button } from "@/components/Button";
import { useParty } from "@/lib/party";
import { type Colors, space, useStyles } from "@/lib/theme";

export default function InviteScreen() {
  const invite = useParty()?.invite ?? null;
  const styles = useStyles(themed);

  return (
    <SafeAreaView style={styles.screen}>
      <View style={styles.top}>
        <Text accessibilityRole="header" style={styles.title}>
          Invite
        </Text>
        <Button title="Done" kind="quiet" onPress={() => router.back()} />
      </View>
      <Text style={styles.lead}>
        Guests open your link, or paste this code on the first screen. Their phone has to be on
        the same Wi-Fi as yours.
      </Text>
      {invite !== null && (
        <>
          <Text selectable style={styles.code}>
            {invite}
          </Text>
          <Button
            title="Share a link"
            onPress={() => void Share.share({ message: `com.fissa://join?invite=${invite}` })}
          />
        </>
      )}
    </SafeAreaView>
  );
}

const themed = (color: Colors) =>
  StyleSheet.create({
    screen: {
      flex: 1,
      backgroundColor: color.background,
      paddingHorizontal: space.m,
      gap: space.m,
      width: "100%",
      maxWidth: 480,
      alignSelf: "center",
    },
    top: {
      flexDirection: "row",
      alignItems: "center",
      justifyContent: "space-between",
      paddingTop: space.m,
    },
    title: { color: color.text, fontSize: 24, fontWeight: "700" },
    lead: { color: color.muted, fontSize: 17, lineHeight: 25 },
    code: {
      color: color.text,
      fontSize: 14,
      lineHeight: 20,
      fontFamily: "Menlo",
      padding: space.m,
      borderRadius: 14,
      backgroundColor: color.surface,
    },
  });
