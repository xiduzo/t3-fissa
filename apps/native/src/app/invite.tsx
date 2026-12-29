import { useState } from "react";
import { Share, StyleSheet, useWindowDimensions, View } from "react-native";

import { Banner } from "@/components/Banner";
import { Button } from "@/components/Button";
import { Card } from "@/components/Card";
import { EmptyState } from "@/components/EmptyState";
import { QrCode } from "@/components/QrCode";
import { Screen } from "@/components/Screen";
import { Column } from "@/components/start/Column";
import { CloseButton } from "@/components/CloseButton";
import { goBack } from "@/components/start/navigate";
import { inviteLink, joinPage } from "@/components/start/words";
import { Text, Title } from "@/components/Text";
import { partyName } from "@/lib/format";
import { reason, useParty } from "@/lib/party";
import { radius, space } from "@/lib/theme";

/** The widest the QR code is drawn, in points. */
const CODE_SIZE = 300;

/** The fissa's invite: a QR code to scan, a link to share and a code to paste. */
export default function InviteScreen() {
  const party = useParty();
  const [problem, setProblem] = useState<string | null>(null);
  const invite = party?.invite ?? null;
  const { width } = useWindowDimensions();

  const close = <CloseButton onPress={goBack} />;

  if (party === null || invite === null) {
    return (
      <Screen headed>
        <Column fill gap={space.m}>
          {close}
          <EmptyState
            action={{ title: "Close", onPress: goBack }}
            body="Start or join a fissa first. Then you can bring people in."
            icon="link"
            title="No fissa to invite to"
          />
        </Column>
      </Screen>
    );
  }

  const share = (message: string) => {
    setProblem(null);
    Share.share({ message }).catch((error: unknown) =>
      setProblem(reason(error)),
    );
  };

  return (
    <Screen headed
      scroll
      footer={
        <Column>
          <Button
            icon="share"
            title="Share the link"
            onPress={() =>
              share(`Join ${partyName(party)} on Fissa: ${inviteLink(invite)}`)
            }
          />
        </Column>
      }
    >
      <Column>
        {close}
        <View style={styles.head}>
          <Title>Bring people in</Title>
          <Text tone="muted">
            People on the same Wi-Fi scan the code or open your link, and
            they're in.
          </Text>
        </View>
        <View style={styles.scan}>
          <View style={styles.paper}>
            <QrCode
              label={`QR code to join ${partyName(party)}`}
              size={Math.min(CODE_SIZE, width - 2 * (space.l + space.m))}
              value={inviteLink(invite)}
            />
          </View>
          <Text center tone="muted" variant="small">
            {joinPage === undefined || joinPage === ""
              ? 'In Fissa, tap "Have an invite code?" and scan this.'
              : 'Scan it with a phone\'s camera, or in Fissa under "Have an invite code?".'}
          </Text>
        </View>
        <Card gap={space.s}>
          <Text variant="overline" tone="faint">
            Invite code
          </Text>
          <Text
            accessibilityHint="Hold to select and copy"
            selectable
            variant="small"
          >
            {invite}
          </Text>
          <Button
            icon="copy"
            kind="quiet"
            size="small"
            title="Share the code"
            onPress={() => share(invite)}
          />
        </Card>
        {problem !== null && (
          <Banner
            body={problem}
            icon="alert-circle"
            kind="problem"
            title="Sharing didn't open"
          />
        )}
      </Column>
    </Screen>
  );
}

const styles = StyleSheet.create({
  head: { gap: space.s },
  scan: { alignItems: "center", gap: space.s },
  paper: {
    backgroundColor: "#FFFFFF",
    borderRadius: radius.m,
    overflow: "hidden",
  },
});
