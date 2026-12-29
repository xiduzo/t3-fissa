import { StyleSheet, View } from "react-native";

import { openPage, privacyPage, termsPage } from "@/lib/site";

import { Button } from "./Button";
import { Text } from "./Text";

/**
 * What a member agrees to by going on, with a link to each page. It stands
 * where they first meet Fissa or the Spotify sign-in: Spotify's Developer
 * Terms ask the app to show its terms and its privacy policy before a
 * member connects an account.
 */
export function Legal() {
  return (
    <View style={styles.all}>
      <Text center tone="faint" variant="caption">
        By going on you agree to Fissa's terms of use. The privacy policy says what Fissa keeps, and where.
      </Text>
      <View style={styles.links}>
        <Button
          kind="ghost"
          label="Read the terms of use"
          onPress={() => openPage(termsPage)}
          size="small"
          title="Terms of use"
        />
        <Button
          kind="ghost"
          label="Read the privacy policy"
          onPress={() => openPage(privacyPage)}
          size="small"
          title="Privacy policy"
        />
      </View>
    </View>
  );
}

const styles = StyleSheet.create({
  all: { gap: 2, alignItems: "center" },
  links: { flexDirection: "row", flexWrap: "wrap", justifyContent: "center", gap: 8 },
});
