// Every primitive in its states, for checking the design system by eye.
// Open it with the link com.fissa://gallery. Not part of any flow.

import { useLocalSearchParams } from "expo-router";
import type { Playing, Waiting } from "fissa-node";
import { type ReactNode, useState } from "react";
import { View } from "react-native";

import { Avatar, AvatarStack } from "@/components/Avatar";
import { Banner } from "@/components/Banner";
import { Button } from "@/components/Button";
import { Card } from "@/components/Card";
import { Cover } from "@/components/Cover";
import { EmptyState } from "@/components/EmptyState";
import { Icon } from "@/components/Icon";
import { IconButton } from "@/components/IconButton";
import { NowPlaying } from "@/components/NowPlaying";
import { Badge, Pill } from "@/components/Pill";
import { ProgressBar } from "@/components/ProgressBar";
import { QueueRow } from "@/components/QueueRow";
import { Row } from "@/components/Row";
import { Screen } from "@/components/Screen";
import { Segmented } from "@/components/Segmented";
import { Sheet } from "@/components/Sheet";
import { Skeleton } from "@/components/Skeleton";
import { Stepper } from "@/components/Stepper";
import { Text, Title } from "@/components/Text";
import { Toggle } from "@/components/Toggle";
import { allColors, type TypeVariant, useColors } from "@/lib/theme";

const nothing = () => undefined;

const people = [{ name: "Noor" }, { name: "Ayo" }, { name: "Lise" }, { name: "Tim" }, { name: "Kai" }];

const playing: Playing = {
  track: {
    id: "padam",
    name: "Padam Padam",
    artists: ["Kylie Minogue"],
    image: null,
    durationMs: 218_000,
    explicit: false,
  },
  startedAtMs: Date.now() - 72_000,
  durationMs: 218_000,
  skipped: false,
  addedByName: "Ayo",
  addedByMe: false,
};

function waiting(name: string, artist: string, score: number, myVote: Waiting["myVote"], mine = false): Waiting {
  return {
    track: { id: name, name, artists: [artist], image: null, durationMs: 200_000, explicit: false },
    addedBy: "",
    addedByName: "Noor",
    addedByMe: mine,
    score,
    myVote,
    startsAtMs: Date.now() + 5 * 60_000,
    boost: 0,
    tags: [],
    shieldedUntilMs: null,
  };
}

const variants: TypeVariant[] = [
  "display",
  "title",
  "headline",
  "heading",
  "subhead",
  "button",
  "item",
  "label",
  "body",
  "strong",
  "small",
  "caption",
  "captionStrong",
  "overline",
];

/**
 * One part of the gallery. `/gallery?only=buttons,sheets` shows just the parts
 * whose name starts with one of those words: a simulator cannot be scrolled
 * from the command line.
 */
function Section({ name, children }: { name: string; children: ReactNode }) {
  const { only } = useLocalSearchParams<{ only?: string }>();
  if (only !== undefined && !only.split(",").some((word) => name.toLowerCase().startsWith(word.toLowerCase()))) {
    return null;
  }
  return (
    <View style={{ gap: 12 }}>
      <Text variant="overline" tone="faint">
        {name}
      </Text>
      {children}
    </View>
  );
}

function Line({ children }: { children: ReactNode }) {
  return <View style={{ flexDirection: "row", alignItems: "center", flexWrap: "wrap", gap: 12 }}>{children}</View>;
}

export default function Gallery() {
  const [chip, setChip] = useState<"room" | "playlists" | "recent">("room");
  const [spots, setSpots] = useState(5);
  const [skipAt, setSkipAt] = useState(-3);
  const [duels, setDuels] = useState(true);
  const [explicit, setExplicit] = useState(false);
  const [sheet, setSheet] = useState<"light" | "dark" | null>(null);
  const [keep, setKeep] = useState(true);
  const color = useColors();

  return (
    <Screen scroll gap={32}>
      <Title>Gallery</Title>

      <Section name="Themes">
        {allColors.map(({ name, color }) => (
          <Line key={name}>
            {[color.background, color.bar, color.accent, color.gradient[1], color.light].map((fill) => (
              <View
                key={fill}
                style={{ width: 36, height: 36, borderRadius: 8, backgroundColor: fill, borderWidth: 1, borderColor: "#FFFFFF30" }}
              />
            ))}
            <Text variant="caption" tone="muted">
              {name}
            </Text>
          </Line>
        ))}
      </Section>

      <Section name="Type">
        {variants.map((variant) => (
          <Text key={variant} variant={variant}>
            {variant} · Mila's kitchen
          </Text>
        ))}
        <Line>
          {(["text", "muted", "faint", "accent", "problem", "warning", "ok"] as const).map((tone) => (
            <Text key={tone} tone={tone} variant="strong">
              {tone}
            </Text>
          ))}
        </Line>
      </Section>

      <Section name="Buttons">
        <Button icon="radio" title="Allow nearby" onPress={nothing} />
        <Button kind="outline" title="Start with Friday night" onPress={nothing} />
        <Button kind="quiet" title="Quiet" onPress={nothing} />
        <Button kind="ghost" title="Not now" onPress={nothing} />
        <Button busy title="Busy" onPress={nothing} />
        <Button disabled title="Disabled" onPress={nothing} />
        <Button tone="problem" title="Sign in to Spotify" onPress={nothing} />
        <Line>
          <Button icon="plus" size="small" title="Add" onPress={nothing} />
          <Button icon="arrow-up" kind="quiet" size="small" title="Vote" onPress={nothing} />
          <Button kind="outline" size="small" title="Outline" onPress={nothing} />
          <Button size="small" tone="problem" title="Settings" onPress={nothing} />
        </Line>
        <Line>
          <IconButton icon="x" label="Close" onPress={nothing} />
          <IconButton icon="check" kind="filled" label="Added" onPress={nothing} />
          <IconButton icon="plus" kind="outline" label="Add" onPress={nothing} />
          <IconButton icon="more-vertical" kind="soft" label="More" onPress={nothing} />
        </Line>
      </Section>

      <Section name="Covers and faces">
        <Line>
          <Cover uri={null} size={48} />
          <Cover uri={null} size={56} />
          <Cover uri={null} size={104} />
          <Cover uri="https://i.scdn.co/image/ab67616d00001e02ccdddd46119a4ff53eaf1f5d" size={104} />
        </Line>
        <Line>
          <Avatar name="Noor" />
          <Avatar name="Mila" ring size={64} />
          <AvatarStack people={people} total={12} />
          <AvatarStack chip={false} people={people.slice(0, 3)} size={44} />
        </Line>
      </Section>

      <Section name="Pills and badges">
        <Line>
          <Pill icon="radio" label="Happening here" tone="accent" />
          <Pill label="quiet" />
          <Pill label="boost +3" tone="warning" />
          <Pill label="duel called" tone="outline" />
          <Pill icon="check" label="Designed" tone="ok" />
          <Pill label="light" tone="light" />
        </Line>
        <Line>
          <Badge value={9} />
          <Badge value="+42" tone="light" />
          <Badge icon="star" value={86} tone="warning" />
          <Badge value={3} tone="problem" />
        </Line>
      </Section>

      <Section name="Now playing">
        <NowPlaying addedByName="Ayo" cover={104} playing={playing} waiting={3} />
        <NowPlaying cover={104} playing={null} waiting={3} />
        <NowPlaying
          cover={104}
          emptyAction={{ title: "Fill from Friday night", onPress: nothing, icon: "zap" }}
          emptySecondary={{ title: "Add a song myself", onPress: nothing }}
          playing={null}
          waiting={0}
        />
        <NowPlaying addedByName="Ayo" cover={220} playing={playing} waiting={3} />
      </Section>

      <Section name="Queue rows">
        <View style={{ gap: 4 }}>
          <QueueRow
            addedByName="Ayo"
            waiting={{ ...waiting("One More Time", "Daft Punk", 7, null), linedUp: true }}
            onVote={nothing}
          />
          <QueueRow addedByName="Noor" waiting={waiting("Levitating", "Dua Lipa", 5, "up")} onVote={nothing} />
          <QueueRow
            hint="yours · in about 5 min"
            waiting={waiting("Mr. Brightside", "The Killers", 3, null, true)}
            onVote={nothing}
          />
          <QueueRow addedByName="Tim" waiting={waiting("Flowers", "Miley Cyrus", -2, "down")} onVote={nothing} />
          <QueueRow waiting={waiting("Dancing On My Own", "Robyn", 0, null, true)} onVote={nothing} />
        </View>
      </Section>

      <Section name="Banners">
        <Banner body="Anyone in the room sees your fissa on their home screen. No code to share." title="Noor, Ayo and Lise walked in">
          <AvatarStack chip={false} people={people.slice(0, 3)} size={44} />
        </Banner>
        <Banner icon="zap" kind="strip" note="get ready" title="Song duel after the next song" />
        <Banner
          action={{ title: "Settings", onPress: nothing }}
          body="Turn one on to find fissas nearby"
          icon="wifi-off"
          kind="problem"
          title="Wi-Fi and Bluetooth are off"
        />
        <Banner body="Your 2 votes count once you're back" icon="wifi-off" kind="pending" title="Reconnecting…" />
      </Section>

      <Section name="Cards">
        <Card>
          <Text variant="subhead">Plain</Text>
          <Text tone="muted">A faint fill.</Text>
        </Card>
        <Card kind="outline">
          <Text variant="subhead">Outline</Text>
        </Card>
        <Card kind="tint">
          <Text variant="subhead">Tint</Text>
          <Text tone="muted">The member's own.</Text>
        </Card>
        <Card kind="light">
          <Text variant="subhead">Light</Text>
          <Text tone="muted">Text turns dark by itself.</Text>
          <Button size="small" title="Done" onPress={nothing} />
        </Card>
        <Card kind="gradient" padding={20}>
          <Text variant="subhead">You're the host</Text>
          <Text tone="muted">Only you can skip, pause or remove songs.</Text>
          <Button icon="award" size="small" title="Make someone else host" onPress={nothing} />
        </Card>
      </Section>

      <Section name="Rows, steppers and toggles">
        <Text variant="overline" tone="faint">
          The queue
        </Text>
        <Card padding={0} gap={0} style={{ paddingHorizontal: 16, paddingVertical: 4 }}>
          <Row icon="edit-2" label="Name" onPress={nothing} value="Mila's kitchen" />
          <Row
            hint="every hour"
            icon="music"
            label="Songs per person"
            right={<Stepper label="Songs per person" max={20} min={1} onChange={setSpots} value={spots} />}
          />
          <Row
            hint="votes down"
            icon="skip-forward"
            label="Skip a song at"
            right={<Stepper label="Skip a song at" max={-1} min={-10} onChange={setSkipAt} value={skipAt} />}
          />
          <Row
            hint="every 6 songs"
            icon="zap"
            label="Song duels"
            right={<Toggle label="Song duels" onChange={setDuels} value={duels} />}
          />
          <Row
            divider={false}
            icon="alert-circle"
            label="Explicit songs"
            right={<Toggle label="Explicit songs" onChange={setExplicit} value={explicit} />}
          />
        </Card>
        <View>
          <Row divider={false} hint="Add songs you already love" icon="check" iconKind="filled" label="Connect Spotify" large />
          <Row divider={false} hint="See fissas in the room you're in" icon="wifi" iconKind="circle" label="Find people nearby" large />
          <Row dim divider={false} hint="Only when your song is up or a duel starts" icon="bell" iconKind="circle" label="Let us ping you" large />
          <Row
            divider={false}
            hint="Ready to play"
            icon="speaker"
            label="Kitchen speaker"
            large
            onPress={nothing}
            right={<Icon color={color.accent} name="check-circle" size={20} />}
          />
        </View>
      </Section>

      <Section name="Segments">
        <Segmented
          onChange={setChip}
          options={[
            { key: "room", label: "For this room" },
            { key: "playlists", label: "Your playlists" },
            { key: "recent", label: "Recent" },
          ]}
          value={chip}
        />
      </Section>

      <Section name="Progress and loading">
        <ProgressBar value={0.35} />
        <ProgressBar height={6} segments={5} value={3 / 5} />
        <Line>
          <Skeleton height={64} radius={14} width={64} />
          <View style={{ flex: 1, gap: 8 }}>
            <Skeleton height={14} width="70%" />
            <Skeleton height={10} width="40%" />
          </View>
        </Line>
      </Section>

      <Section name="Empty states">
        <EmptyState
          action={{ title: "Find songs that fit", onPress: nothing, icon: "search" }}
          body="You can add 5 songs this hour. The room's into sing-alongs right now."
          boxed
          icon="music"
          title="Nothing of yours in the queue"
        />
        <EmptyState
          action={{ title: "Ping Mila", onPress: nothing, icon: "bell" }}
          body="Mila's phone stopped the music. The queue is safe. Only Mila can start it again."
          boxed
          icon="volume-x"
          title="The music stopped"
          tone="problem"
        />
      </Section>

      <Section name="Sheets">
        <Button kind="outline" title="Open a light sheet" onPress={() => setSheet("light")} />
        <Button kind="outline" title="Open a dark sheet" onPress={() => setSheet("dark")} />
      </Section>

      <Sheet
        body="The party goes on. Your 3 songs stay in the queue."
        onClose={() => setSheet(null)}
        title="Heading home?"
        visible={sheet === "light"}
      >
        <View>
          <Row label="Save tonight as a Spotify playlist" right={<Toggle label="Save tonight" onChange={setKeep} value={keep} />} />
          <Row divider={false} label="Leave my songs in the queue" right={<Toggle label="Leave my songs" onChange={setKeep} value={!keep} />} />
        </View>
        <Button title="Leave fissa" onPress={() => setSheet(null)} />
        <Button kind="ghost" title="Stay a bit longer" onPress={() => setSheet(null)} />
      </Sheet>
      <Sheet onClose={() => setSheet(null)} tone="dark" visible={sheet === "dark"}>
        <Line>
          <Cover uri={null} size={64} />
          <View style={{ flex: 1, gap: 2 }}>
            <Text variant="heading">Levitating</Text>
            <Text variant="small" tone="muted">
              Dua Lipa · added by Noor · #1 next
            </Text>
          </View>
        </Line>
        <Line>
          <View style={{ flex: 1 }}>
            <Button icon="arrow-up" title="Push it up" onPress={nothing} />
          </View>
          <View style={{ flex: 1 }}>
            <Button icon="arrow-down" kind="quiet" title="Push it down" onPress={nothing} />
          </View>
        </Line>
        <View>
          <Row hint="Keep it after tonight" icon="heart" label="Save to your Spotify" onPress={nothing} />
          <Row divider={false} hint="Asks the room to skip it" icon="flag" label="Not for this room" onPress={nothing} />
        </View>
      </Sheet>
    </Screen>
  );
}
