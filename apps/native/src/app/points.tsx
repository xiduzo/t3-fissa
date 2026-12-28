// "Use your points": what points buy, who has the most tonight, and what
// everyone spent.

import { Redirect, router } from "expo-router";
import * as fissa from "fissa-node";
import { useState } from "react";
import { ScrollView, StyleSheet, View } from "react-native";

import { Banner } from "@/components/Banner";
import { Button } from "@/components/Button";
import { Card } from "@/components/Card";
import { Cover } from "@/components/Cover";
import { Column } from "@/components/host/Column";
import { Icon } from "@/components/Icon";
import { IconButton } from "@/components/IconButton";
import { OfferRow } from "@/components/points/OfferRow";
import { PointsPill } from "@/components/points/PointsPill";
import { SpendFeed } from "@/components/points/SpendFeed";
import { TonightsDJs } from "@/components/points/TonightsDJs";
import { askToCut } from "@/components/points/TrackSpends";
import {
  buyTitle,
  buyWords,
  isPending,
  offerProblem,
  points as count,
  promised,
  spendRefusal,
} from "@/components/points/words";
import { Row } from "@/components/Row";
import { Screen } from "@/components/Screen";
import { Segmented } from "@/components/Segmented";
import { Sheet } from "@/components/Sheet";
import { Skeleton } from "@/components/Skeleton";
import { Text, Title } from "@/components/Text";
import { partyName, useNow } from "@/lib/format";
import { act, useParty } from "@/lib/party";
import { radius, space, useColors } from "@/lib/theme";

type Show = "spend" | "djs" | "spent";

const shows: readonly { key: Show; label: string }[] = [
  { key: "spend", label: "Spend" },
  { key: "djs", label: "Tonight's DJs" },
  { key: "spent", label: "Spent tonight" },
];

const titles: Record<Show, string> = {
  spend: "Use your points",
  djs: "Tonight's DJs",
  spent: "Spent tonight",
};

function back() {
  if (router.canGoBack()) {
    router.back();
  } else {
    router.replace("/party");
  }
}

export default function Points() {
  const party = useParty();
  const color = useColors();
  const now = useNow(15_000);
  const [show, setShow] = useState<Show>("spend");
  const [what, setWhat] = useState<fissa.Buy>("boost");
  const [song, setSong] = useState<string | null>(null);
  const [choosing, setChoosing] = useState(false);
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);

  if (party === null) {
    return (
      <Screen gap={space.m}>
        <Head title={titles.spend} />
        <View accessibilityLabel="Loading your points" accessibilityRole="progressbar" accessible style={styles.rows}>
          <Skeleton height={64} radius={radius.l} />
          {Array.from({ length: 5 }, (_, at) => (
            <Skeleton height={56} key={at} radius={radius.l} />
          ))}
        </View>
      </Screen>
    );
  }
  if (party.over) {
    return <Redirect href="/recap" />;
  }
  if (party.invite === null) {
    return <Redirect href="/" />;
  }

  const { shop } = party;
  const mine = party.queue
    .map((waiting, at) => ({ waiting, place: at + 1 }))
    .filter(({ waiting }) => waiting.addedByMe);
  const chosen = mine.find(({ waiting }) => waiting.track.id === song) ?? mine[0] ?? null;
  const offer = shop.offers.find((each) => each.what === what) ?? shop.offers[0] ?? null;
  const takesSong = offer !== null && offer.what !== "extraSpot";
  const why = offer === null ? null : offerProblem(offer, party.points, chosen?.waiting ?? null);
  const waits = shop.pending.length;

  const buy = (bought: fissa.Buy, track: string | undefined) => {
    setProblem(null);
    setBusy(true);
    act(() => fissa.spend(bought, track))
      .catch((error: unknown) => setProblem(spendRefusal(error)))
      .finally(() => setBusy(false));
  };
  const press = () => {
    if (offer === null) {
      return;
    }
    const track = takesSong ? chosen?.waiting.track : undefined;
    if (offer.what === "cutTheLine" && track !== undefined) {
      // The one spend that is not cheap asks first.
      askToCut(track.name, offer.price, party.points, () => buy("cutTheLine", track.id));
    } else {
      buy(offer.what, track?.id);
    }
  };

  const footer =
    show !== "spend" || offer === null ? undefined : why !== null ? (
      <Text accessibilityRole="alert" center tone="muted" variant="small" style={styles.why}>
        {why}
      </Text>
    ) : (
      <Button
        busy={busy}
        icon={buyWords(offer.what).icon}
        label={
          takesSong && chosen !== null
            ? `${buyWords(offer.what).title} ${chosen.waiting.track.name} for ${count(offer.price)}`
            : `${buyWords(offer.what).title} for ${count(offer.price)}`
        }
        onPress={press}
        title={buyTitle(offer.what, offer.price, takesSong ? (chosen?.waiting.track.name ?? null) : null)}
      />
    );

  const spend = (
    <ScrollView contentContainerStyle={styles.scroll} showsVerticalScrollIndicator={false} style={styles.fill}>
      <Text tone="muted" variant="small">
        Everyone starts with 50. Votes on your songs earn you points, a song that plays earns its score again, and a
        skip by the host costs 5.
      </Text>
      {problem !== null && (
        <Banner
          action={{ title: "OK", onPress: () => setProblem(null) }}
          icon="alert-circle"
          kind="problem"
          title={problem}
        />
      )}
      {waits > 0 && (
        <Banner
          body={`Your points go when the phone that plays the music says yes. ${count(promised(shop))} are promised.`}
          icon="clock"
          kind="pending"
          title={waits === 1 ? "1 spend is on its way" : `${waits} spends are on their way`}
        />
      )}

      {chosen === null ? (
        <Card kind="dashed">
          <Text variant="item">None of your songs wait in the queue</Text>
          <Text tone="muted" variant="caption">
            Points work on your own songs. Add one, then boost it, cut the line or call a duel.
          </Text>
          {party.ending === null && (
            <Button icon="plus" kind="quiet" onPress={() => router.dismissTo("/add")} size="small" title="Add a song" />
          )}
        </Card>
      ) : (
        <View
          style={[
            styles.song,
            { backgroundColor: color.tint, borderColor: color.tintLine },
            !takesSong && styles.aside,
          ]}
        >
          <Cover size={44} uri={chosen.waiting.track.image} />
          <View
            accessibilityLabel={`Your song: ${chosen.waiting.track.name}, number ${chosen.place} in the queue`}
            accessible
            style={styles.text}
          >
            <Text numberOfLines={1} variant="item">
              {chosen.waiting.track.name}
            </Text>
            <Text numberOfLines={1} tone="muted" variant="caption">
              your song · #{chosen.place} in the queue
            </Text>
          </View>
          {mine.length > 1 && (
            <Button
              kind="quiet"
              label="Choose another of your songs"
              onPress={() => setChoosing(true)}
              size="small"
              title="Change"
            />
          )}
        </View>
      )}

      <View style={styles.offers}>
        {shop.offers.map((each) => (
          <OfferRow
            chosen={each.what === offer?.what}
            key={each.what}
            off={offerProblem(each, party.points, chosen?.waiting ?? null) !== null}
            offer={each}
            onChoose={() => {
              setProblem(null);
              setWhat(each.what);
            }}
            pending={isPending(shop, each.what, each.what === "extraSpot" ? null : (chosen?.waiting.track.id ?? null))}
          />
        ))}
      </View>
    </ScrollView>
  );

  return (
    <Screen footer={footer} gap={space.m}>
      <Column fill>
        <View style={styles.top}>
          <Head eyebrow={show === "spend" ? undefined : partyName(party)} points={party.points} title={titles[show]} />
          <Segmented onChange={setShow} options={shows} value={show} />
        </View>
        {show === "spend" ? (
          spend
        ) : show === "djs" ? (
          <TonightsDJs members={party.members} now={now} />
        ) : (
          <SpendFeed spends={shop.spends} />
        )}
      </Column>

      <Sheet onClose={() => setChoosing(false)} title="Which song?" tone="dark" visible={choosing}>
        <View>
          {mine.map(({ waiting, place }, at) => {
            const on = waiting.track.id === chosen?.waiting.track.id;
            return (
              <Row
                divider={at < mine.length - 1}
                hint={`#${place} in the queue${on ? " · chosen" : ""}`}
                key={waiting.track.id}
                label={waiting.track.name}
                large
                onPress={() => {
                  setSong(waiting.track.id);
                  setChoosing(false);
                }}
                right={on ? <Icon color={color.accent} name="check" size={18} /> : <View style={styles.noCheck} />}
              />
            );
          })}
        </View>
      </Sheet>
    </Screen>
  );
}

function Head({ title, eyebrow, points }: { title: string; eyebrow?: string; points?: number }) {
  return (
    <View style={styles.head}>
      <IconButton icon="arrow-left" label="Back" onPress={back} size={40} />
      <View style={styles.fill}>
        {eyebrow !== undefined && (
          <Text numberOfLines={1} tone="accent" variant="captionStrong">
            {eyebrow}
          </Text>
        )}
        <Title numberOfLines={1}>{title}</Title>
      </View>
      {points !== undefined && <PointsPill points={points} />}
    </View>
  );
}

const styles = StyleSheet.create({
  fill: { flex: 1 },
  top: { gap: space.m },
  head: { flexDirection: "row", alignItems: "center", gap: 8, marginLeft: -8, paddingTop: space.s },
  rows: { gap: space.s },
  scroll: { gap: space.m, paddingBottom: space.l },
  song: {
    flexDirection: "row",
    alignItems: "center",
    gap: 12,
    borderRadius: radius.l,
    borderWidth: 1,
    padding: 10,
  },
  aside: { opacity: 0.5 },
  text: { flex: 1, gap: 2 },
  offers: { gap: 4 },
  noCheck: { width: 18 },
  why: { paddingVertical: space.m },
});
