import { useState } from "react";
import { StyleSheet, View } from "react-native";

import { Button } from "@/components/Button";
import { Card } from "@/components/Card";
import { Icon } from "@/components/Icon";
import { Text } from "@/components/Text";
import { signIn } from "@/lib/spotify";
import { useColors } from "@/lib/theme";

import { refusal } from "./words";

interface Props {
  /** Spotify knew this device and no longer does. Default false: it never signed in. */
  signedOut?: boolean;
  /** The member signed in. */
  onSignedIn?: () => void;
}

/** Asks the member to sign in to Spotify, which searching needs for now. */
export function SpotifyCard({ signedOut = false, onSignedIn }: Props) {
  const color = useColors();
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);

  const start = () => {
    setBusy(true);
    setProblem(null);
    // A guest signs in to search, not to play.
    signIn(false)
      .then((done) => {
        if (done) {
          onSignedIn?.();
        }
      })
      .catch((error: unknown) => setProblem(refusal(error)))
      .finally(() => setBusy(false));
  };

  return (
    <Card gap={14} style={{ backgroundColor: color.problemTint, borderWidth: 1, borderColor: color.problemLine }}>
      <View style={styles.head}>
        <Icon color={color.problem} name="alert-circle" size={22} />
        <Text accessibilityRole="header" variant="subhead" style={styles.fill}>
          {signedOut ? "Spotify signed you out" : "Spotify needs you"}
        </Text>
      </View>
      <Text tone="muted" variant="small">
        {signedOut ? "Sign in again to add songs." : "Sign in to add songs."} Searching goes through your own
        Spotify account for now. You can still vote without it.
      </Text>
      {problem !== null && (
        <Text accessibilityRole="alert" tone="problem" variant="small">
          {problem}
        </Text>
      )}
      <Button busy={busy} onPress={start} title="Sign in to Spotify" tone="problem" />
    </Card>
  );
}

const styles = StyleSheet.create({
  head: { flexDirection: "row", alignItems: "center", gap: 10 },
  fill: { flex: 1 },
});
