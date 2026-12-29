// Every primitive in its states, for checking the design system by eye.
// Open it with the link com.fissa://gallery. Not part of any flow.

import { FieldGroup, Host, ListItem } from "@expo/ui";
import { type Href, router, useLocalSearchParams } from "expo-router";
import type { Duel, Playing, Playlist, Recap, Track, Waiting } from "fissa-node";
import { type ReactNode, useEffect, useState } from "react";
import { Image, View } from "react-native";

import { Avatar, AvatarStack } from "@/components/Avatar";
import { Banner } from "@/components/Banner";
import { Button } from "@/components/Button";
import { Card } from "@/components/Card";
import { Cover } from "@/components/Cover";
import { EmptyState } from "@/components/EmptyState";
import { Explicit, SongName } from "@/components/Explicit";
import { clearList, rowFill } from "@/components/formLook";
import { Glyph } from "@/components/Glyph";
import { WonTheRoom } from "@/components/host/WonTheRoom";
import { Icon } from "@/components/Icon";
import { IconButton } from "@/components/IconButton";
import { Legal } from "@/components/Legal";
import { NowPlaying } from "@/components/NowPlaying";
import { NextRace } from "@/components/party/NextRace";
import { SongRow } from "@/components/party/SongRow";
import { type Looked, SongSheet } from "@/components/party/SongSheet";
import { TrackSheet } from "@/components/party/TrackSheet";
import { YourSong } from "@/components/party/YourSong";
import { Badge, Pill } from "@/components/Pill";
import { DuelResult } from "@/components/points/DuelResult";
import { DuelStage } from "@/components/points/DuelStage";
import { ProgressBar } from "@/components/ProgressBar";
import { QueueRow } from "@/components/QueueRow";
import { Row } from "@/components/Row";
import { Screen } from "@/components/Screen";
import { Segmented } from "@/components/Segmented";
import { Sheet } from "@/components/Sheet";
import { Skeleton } from "@/components/Skeleton";
import { SpotifyLink } from "@/components/SpotifyLink";
import { NearbyCard } from "@/components/start/NearbyCard";
import { PlaylistPicker } from "@/components/start/PlaylistPicker";
import { SongChoice } from "@/components/start/SongChoice";
import { Stepper } from "@/components/Stepper";
import { Text, Title } from "@/components/Text";
import { Toggle } from "@/components/Toggle";
import { openPage, privacyPage, termsPage } from "@/lib/site";
import { allColors, type TypeVariant, useColors } from "@/lib/theme";

const nothing = () => undefined;

const people = [{ name: "Noor" }, { name: "Ayo" }, { name: "Lise" }, { name: "Tim" }, { name: "Kai" }];

/** A picture that is not from Spotify, for a cover that has one: the app's own icon. */
const madeUpArt = Image.resolveAssetSource(require("../../assets/images/icon.png") as number)?.uri ?? null;

const playing: Playing = {
  track: {
    id: "velvet",
    name: "Velvet Stairs",
    artists: ["Mara Linde"],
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

// Made-up songs, artists and playlists for the states that show Spotify's
// rules: the explicit mark, the logo and the link. None of it is on Spotify
// by our doing, and none has a cover.
function song(id: string, name: string, artist: string, explicit = false): Track {
  return { id, name, artists: [artist], image: null, durationMs: 203_000, explicit };
}

const lanterns = song("made-up-1", "Paper Lanterns", "The Okapi Club", true);
const bakery = song("made-up-2", "Midnight Bakery", "Ines Varga");
const elevator = song("made-up-3", "Glass Elevator (Tomo's Very Long Rooftop Version)", "Tomo & the Tides", true);
const tuesday = song("made-up-4", "Slow Tuesday", "Okapi Nights");

const explicitPlaying: Playing = {
  track: lanterns,
  startedAtMs: Date.now() - 41_000,
  durationMs: lanterns.durationMs,
  skipped: false,
  addedByName: "Lise",
  addedByMe: false,
};

function waitingFor(track: Track, score: number, mine = false): Waiting {
  return {
    track,
    addedBy: "",
    addedByName: "Kai",
    addedByMe: mine,
    score,
    myVote: null,
    startsAtMs: Date.now() + 4 * 60_000,
    boost: 0,
    tags: [],
    shieldedUntilMs: null,
  };
}

// One object, not a new one on each draw: the track sheet keeps the last
// song it was given and would see a new one every time.
const sheetSong = waitingFor(elevator, 3);

const madeUpPlaylists: Playlist[] = [
  { id: "made-up-list-1", name: "Kitchen at midnight", image: null, tracks: 42 },
  { id: "made-up-list-2", name: "Sunday slow", image: null, tracks: 1 },
  { id: "made-up-list-3", name: "Okapi's road trip", image: null, tracks: 87 },
];

const madeUpTop: Recap["top"] = [
  { track: lanterns, score: 9, addedByName: "Lise" },
  { track: bakery, score: 6, addedByName: "Kai" },
  { track: elevator, score: 4, addedByName: "" },
];

/** A duel between two made-up songs. `decided` is the one that the room picked. */
function madeUpDuel(decided: boolean): Duel {
  const now = Date.now();
  return {
    id: decided ? "made-up-duel-2" : "made-up-duel-1",
    a: { track: lanterns, addedByName: "Lise", addedByMe: false, votes: decided ? 5 : 0, percent: decided ? 63 : 0 },
    b: { track: bakery, addedByName: "Kai", addedByMe: true, votes: decided ? 3 : 0, percent: decided ? 37 : 0 },
    openedAtMs: now,
    // Long enough to look at: a real duel takes ten seconds.
    closesAtMs: now + 10 * 60_000,
    calledByName: "Kai",
    myPick: null,
    decided,
    winner: decided ? lanterns.id : null,
    closedAtMs: decided ? now : null,
  };
}

function lookAt(track: Track): Looked {
  return {
    name: track.name,
    image: track.image,
    explicit: track.explicit,
    second: `${track.artists.join(", ")} · 3:23`,
    spotify: { track: track.id },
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
  // A simulator cannot be tapped from the command line either.
  // `/gallery?only=sheets&open=light` (or `dark`) opens a sheet, and
  // `/gallery?only=sheets&push=/invite` puts a screen over the gallery as a
  // tap would, so a modal screen shows as the platform presents it.
  const { open, push } = useLocalSearchParams<{ open?: string; push?: string }>();
  const [sheet, setSheet] = useState<"light" | "dark" | null>(open === "light" || open === "dark" ? open : null);
  const [keep, setKeep] = useState(true);
  const color = useColors();
  useEffect(() => {
    if (push === undefined) return;
    // A moment later, so that the gallery is on the screen first.
    const later = setTimeout(() => router.push(push as Href), 1500);
    return () => clearTimeout(later);
  }, [push]);
  const [looked, setLooked] = useState<Looked | null>(null);
  const [trackSheet, setTrackSheet] = useState(false);
  const [picked, setPicked] = useState<string | null>(lanterns.id);
  const [list, setList] = useState<string | null>(null);
  // Made once, so that their clocks do not start again on every draw.
  const [openDuel] = useState(() => madeUpDuel(false));
  const [decidedDuel] = useState(() => madeUpDuel(true));
  // The last 80 seconds of a song: "Who plays next?" shows only then.
  const [ending] = useState<Playing>(() => ({
    ...explicitPlaying,
    track: tuesday,
    startedAtMs: Date.now() - (tuesday.durationMs - 80_000),
    durationMs: tuesday.durationMs,
  }));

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
          <Cover uri={madeUpArt} size={104} />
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
        <NowPlaying addedByName="Lise" cover={104} playing={explicitPlaying} waiting={3} />
        <NowPlaying addedByName="Lise" cover={220} playing={explicitPlaying} waiting={3} />
      </Section>

      <Section name="Spotify link">
        <Text tone="muted" variant="small">
          On a phone with the Spotify app, and on one without. The last one asks this phone.
        </Text>
        <SpotifyLink installed track={lanterns.id} />
        <SpotifyLink installed={false} track={lanterns.id} />
        <SpotifyLink installed search="paper lanterns" />
        <SpotifyLink />
      </Section>

      <Section name="Explicit">
        <Line>
          <Explicit mark="E" />
          <Text tone="muted" variant="small">
            everywhere
          </Text>
          <Explicit mark="19" />
          <Text tone="muted" variant="small">
            in South Korea
          </Text>
          <Explicit />
          <Text tone="muted" variant="small">
            on this phone
          </Text>
        </Line>
        <SongName mark="E" track={lanterns} />
        <SongName mark="19" track={lanterns} />
        <SongName lines={2} mark="E" track={elevator} />
        <SongName mark="E" track={lanterns} variant="subhead" />
        <SongName lines={2} mark="19" track={elevator} variant="headline" />
        <SongName track={bakery} />
        <Card kind="light">
          <SongName mark="E" track={lanterns} variant="subhead" />
          <SongName mark="19" track={lanterns} variant="subhead" />
        </Card>
      </Section>

      <Section name="Song rows">
        <Text tone="muted" variant="small">
          The Add tab: Spotify's logo and link above the list. A tap on a row opens the closer look.
        </Text>
        <View>
          <View style={{ paddingBottom: 16 }}>
            <SpotifyLink search="paper" />
          </View>
          <SongRow onPress={() => setLooked(lookAt(lanterns))} second="The Okapi Club · 3:23" track={lanterns}>
            <Button icon="plus" size="small" title="Add" onPress={nothing} />
          </SongRow>
          <SongRow onPress={() => setLooked(lookAt(bakery))} second="Ines Varga · already queued at #2" track={bakery}>
            <Button icon="arrow-up" kind="quiet" size="small" title="Vote" onPress={nothing} />
          </SongRow>
          <SongRow
            dim
            onPress={() => setLooked(lookAt(elevator))}
            second="Tomo & the Tides · explicit, not in this room"
            track={elevator}
          >
            <Button disabled icon="plus" size="small" title="Add" onPress={nothing} />
          </SongRow>
          <SongRow
            onPress={() =>
              setLooked({
                name: "Kitchen at midnight",
                image: null,
                second: "42 songs",
                spotify: { playlist: "made-up-list-1" },
              })
            }
            second="42 songs"
            track={{ name: "Kitchen at midnight", image: null }}
          >
            <Button icon="plus" kind="quiet" size="small" title="Add" onPress={nothing} />
          </SongRow>
        </View>
        <Button kind="outline" title="Open the closer look" onPress={() => setLooked(lookAt(elevator))} />
        <Button kind="outline" title="Open a track sheet, explicit" onPress={() => setTrackSheet(true)} />
      </Section>

      <Section name="Your songs">
        <View>
          <View style={{ paddingVertical: 8 }}>
            <SpotifyLink />
          </View>
          <YourSong onPress={nothing} place={1} waiting={waitingFor(lanterns, 4, true)} when="up next" />
          <YourSong onPress={nothing} place={3} waiting={waitingFor(elevator, 1, true)} when="in about 9 min" />
          <YourSong onPress={nothing} place={8} waiting={waitingFor(bakery, 0, true)} when={null} />
        </View>
      </Section>

      <Section name="Pick a song">
        <Text tone="muted" variant="small">
          Joining a fissa: one song to bring, from what the member plays most.
        </Text>
        <SpotifyLink />
        <View accessibilityRole="radiogroup" style={{ gap: 24 }}>
          {[lanterns, bakery, tuesday].map((track) => (
            <SongChoice
              key={track.id}
              onPress={() => setPicked(track.id)}
              selected={picked === track.id}
              track={track}
            />
          ))}
        </View>
      </Section>

      <Section name="Playlists to start from">
        <PlaylistPicker chosen={list} onChoose={setList} playlists={madeUpPlaylists} />
        <PlaylistPicker chosen={null} onChoose={nothing} playlists={null} />
      </Section>

      <Section name="Nearby fissa">
        <NearbyCard
          fissa={{
            invite: "",
            name: "Mila's kitchen",
            hostName: "Mila",
            people: 7,
            nowPlaying: { name: lanterns.name, artists: lanterns.artists, image: null, explicit: true },
            protocol: "same",
          }}
          onJoin={nothing}
        />
      </Section>

      <Section name="Recap songs">
        <WonTheRoom top={madeUpTop} />
      </Section>

      <Section name="Duel and race, explicit">
        <DuelStage duel={openDuel} onPick={nothing} />
        <DuelResult cover={148} duel={decidedDuel} streak={0} />
        <Text tone="muted" variant="small">
          "Who plays next?" shows for 80 seconds after the gallery opens.
        </Text>
        <NextRace
          onVote={nothing}
          playing={ending}
          queue={[waitingFor(lanterns, 5), waitingFor(elevator, 3, true), waitingFor(bakery, 1)]}
        />
      </Section>

      <Section name="Legal">
        <Text tone="muted" variant="small">
          The welcome screen and the name screen, under their buttons.
        </Text>
        <Legal />
        <Text tone="muted" variant="small">
          Settings, the section "About Fissa".
        </Text>
        <Host colorScheme="dark" seedColor={color.accent} style={{ height: 190 }}>
          <FieldGroup modifiers={clearList} style={{ backgroundColor: color.background }}>
            <FieldGroup.Section title="About Fissa">
              <ListItem
                leading={<Glyph color={color.accent} name="external-link" />}
                modifiers={rowFill(color.raised)}
                onPress={() => openPage(termsPage)}
              >
                Terms of use
              </ListItem>
              <ListItem
                leading={<Glyph color={color.accent} name="external-link" />}
                modifiers={rowFill(color.raised)}
                onPress={() => openPage(privacyPage)}
              >
                Privacy policy
              </ListItem>
            </FieldGroup.Section>
          </FieldGroup>
        </Host>
      </Section>

      <Section name="Queue rows">
        <View style={{ gap: 4 }}>
          <QueueRow
            addedByName="Ayo"
            waiting={{ ...waiting("Second Sunrise", "Tin Robots", 7, null), linedUp: true }}
            onVote={nothing}
          />
          <QueueRow addedByName="Noor" waiting={waiting("Borrowed Bicycle", "Juno Halve", 5, "up")} onVote={nothing} />
          <QueueRow
            hint="yours · in about 5 min"
            waiting={waiting("Corner Shop Hero", "The Night Buses", 3, null, true)}
            onVote={nothing}
          />
          <QueueRow addedByName="Tim" waiting={waiting("Plastic Tulips", "Cleo Marsh", -2, "down")} onVote={nothing} />
          <QueueRow waiting={waiting("Kitchen Disco for One", "Pim Adeya", 0, null, true)} onVote={nothing} />
          <QueueRow addedByName="Lise" waiting={waitingFor(lanterns, 4)} onVote={nothing} />
          <QueueRow hint="yours · in about 9 min" waiting={waitingFor(elevator, 1, true)} onVote={nothing} />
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
            <Text variant="heading">Borrowed Bicycle</Text>
            <Text variant="small" tone="muted">
              Juno Halve · added by Noor · #1 next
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
      <SongSheet looked={looked} onClose={() => setLooked(null)} />
      <TrackSheet
        onClose={() => setTrackSheet(false)}
        onVote={nothing}
        place={2}
        waiting={trackSheet ? sheetSong : null}
      />
    </Screen>
  );
}
