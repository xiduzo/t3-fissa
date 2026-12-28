// "Time to wrap up?": the host chooses how the night ends, or calls an
// ending off again.

import { Redirect, router } from "expo-router";
import * as fissa from "fissa-node";
import { useEffect, useState } from "react";
import { StyleSheet, View } from "react-native";

import { Button } from "@/components/Button";
import { Card } from "@/components/Card";
import { EmptyState } from "@/components/EmptyState";
import { Choice } from "@/components/host/Choice";
import { Column } from "@/components/host/Column";
import { Problem } from "@/components/host/Problem";
import { useAttempt } from "@/components/host/useAttempt";
import { Icon, type IconName } from "@/components/Icon";
import { Screen } from "@/components/Screen";
import { Sheet } from "@/components/Sheet";
import { Skeleton } from "@/components/Skeleton";
import { Text, Title } from "@/components/Text";
import { personName, timeOfDay } from "@/lib/format";
import { useParty } from "@/lib/party";
import { useColors } from "@/lib/theme";

type Way = fissa.Ending["how"];

/** How long a wind-down lets the queue play on. */
const WIND_DOWN_MIN = 30;

const ways: readonly { how: Way; icon: IconName; label: string; hint: string; start: string }[] = [
  {
    how: "lastTrack",
    icon: "music",
    label: "One last song",
    hint: "Everyone picks the final song",
    start: "Start the last-song vote",
  },
  {
    how: "windDown",
    icon: "clock",
    label: `Wind down in ${WIND_DOWN_MIN} min`,
    hint: "No new songs, the rest still plays",
    start: "Start the wind-down",
  },
  {
    how: "now",
    icon: "power",
    label: "End now for everyone",
    hint: "The music stops now",
    start: "End now for everyone",
  },
];

/** An ending that is already running, in words. */
function running(ending: fissa.Ending): { icon: IconName; title: string; body: string } {
  switch (ending.how) {
    case "lastTrack":
      return {
        icon: "music",
        title: "One last song",
        body: "No new songs. The song with the most votes plays next, and it is the last one.",
      };
    case "windDown":
      return {
        icon: "clock",
        title: `Winding down until ${timeOfDay(ending.untilMs)}`,
        body: "No new songs. The queue plays until it is empty, or until then at the latest.",
      };
    case "now":
      return { icon: "power", title: "The night has ended", body: "The music has stopped for everyone." };
  }
}

/** Closes this screen. Opened on its own, it goes to where the party is. */
function leave(to: "/party" | "/recap" = "/party") {
  if (router.canGoBack()) {
    router.back();
  } else {
    router.replace(to);
  }
}

export default function WrapUp() {
  const party = useParty();
  const color = useColors();
  const [choice, setChoice] = useState<Way>("lastTrack");
  const [asking, setAsking] = useState(false);
  const { problem, busy, attempt } = useAttempt();

  // Once the night is over, the screen under this one shows the recap.
  const over = party?.over === true;
  useEffect(() => {
    if (over) leave("/recap");
  }, [over]);

  if (party === null || over) {
    return (
      <Screen>
        <Column>
          <Title>Time to wrap up?</Title>
          <Skeleton height={64} radius={16} />
          <Skeleton height={64} radius={16} />
          <Skeleton height={64} radius={16} />
        </Column>
      </Screen>
    );
  }
  if (party.invite === null) return <Redirect href="/" />;

  if (!party.isHost) {
    return (
      <Screen>
        <EmptyState
          action={{ title: "Back to the party", onPress: () => leave() }}
          body={`${personName(party.host?.name ?? "")} decides when the night ends.`}
          icon="award"
          title="Only the host wraps up"
        />
      </Screen>
    );
  }

  if (party.ending !== null) {
    const now = running(party.ending);
    return (
      <Screen
        footer={
          <Column>
            <View style={styles.buttons}>
              <Problem text={problem} />
              <Button
                busy={busy}
                kind="outline"
                title="Keep the party going"
                onPress={() => void attempt(() => fissa.end(null)).then((off) => off && leave())}
              />
              <Button disabled={busy} kind="ghost" title="Close" onPress={() => leave()} />
            </View>
          </Column>
        }
      >
        <Column>
          <Title>The night is wrapping up</Title>
          <Card kind="tint" padding={20}>
            <Icon color={color.accent} name={now.icon} size={24} />
            <Text variant="subhead">{now.title}</Text>
            <Text tone="muted" variant="small">
              {now.body}
            </Text>
          </Card>
          <Text tone="faint" variant="caption">
            Calling it off opens the queue for new songs again.
          </Text>
        </Column>
      </Screen>
    );
  }

  const chosen = ways.find((way) => way.how === choice) ?? ways[0]!;
  const start = async (how: Way) => {
    const started = await attempt(() => fissa.end(how, how === "windDown" ? WIND_DOWN_MIN : undefined));
    setAsking(false);
    // After "now" the night is over, and that closes this screen.
    if (started && how !== "now") leave();
  };

  return (
    <Screen
      footer={
        <Column>
          <View style={styles.buttons}>
            <Problem text={problem} />
            <Button
              busy={busy && !asking}
              title={chosen.start}
              tone={choice === "now" ? "problem" : "accent"}
              onPress={() => (choice === "now" ? setAsking(true) : void start(choice))}
            />
            <Button disabled={busy} kind="ghost" title="Keep partying" onPress={() => leave()} />
          </View>
        </Column>
      }
      scroll
    >
      <Column>
        <Title>Time to wrap up?</Title>
        <View accessibilityRole="radiogroup" style={styles.ways}>
          {ways.map((way) => (
            <Choice
              chosen={way.how === choice}
              hint={way.hint}
              icon={way.icon}
              key={way.how}
              label={way.label}
              onPress={() => setChoice(way.how)}
              tone={way.how === "now" ? "problem" : "accent"}
            />
          ))}
        </View>
      </Column>

      <Sheet
        body="The music stops for everyone and nothing more plays tonight."
        onClose={() => setAsking(false)}
        title="End it now?"
        visible={asking}
      >
        <Button busy={busy} title="End now for everyone" tone="problem" onPress={() => void start("now")} />
        <Button disabled={busy} kind="ghost" title="Keep partying" onPress={() => setAsking(false)} />
      </Sheet>
    </Screen>
  );
}

const styles = StyleSheet.create({
  ways: { gap: 8 },
  buttons: { gap: 8 },
});
