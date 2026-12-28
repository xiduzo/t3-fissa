import type { View as PartyView } from "fissa-node";
import type { ReactNode } from "react";
import { StyleSheet, View } from "react-native";

import { Avatar, AvatarStack } from "@/components/Avatar";
import { Banner } from "@/components/Banner";
import { Icon } from "@/components/Icon";
import { personName, timeOfDay } from "@/lib/format";

import { listNames } from "./words";

/** Someone who walked in this long ago is still news. */
const ARRIVAL_MS = 3 * 60_000;
/** A new host is news for this long. */
const HAND_OVER_MS = 5 * 60_000;

interface Props {
  party: PartyView;
  /** The time now, in ms since 1970. */
  now: number;
}

/**
 * What the room should know right now, the most important first and at most
 * two: the fissa is ending, there is a new host, people walked in.
 */
export function PartyNews({ party, now }: Props) {
  const news: ReactNode[] = [];

  if (party.ending?.how === "lastTrack") {
    news.push(<Banner icon="moon" key="ending" kind="strip" note="then the fissa ends" title="This is the last song" />);
  } else if (party.ending?.how === "windDown") {
    news.push(
      <Banner
        icon="moon"
        key="ending"
        kind="strip"
        note="no new songs"
        title={`Winding down until ${timeOfDay(party.ending.untilMs)}`}
      />,
    );
  }

  const handedOver = party.handedOver;
  if (handedOver !== null && party.host !== null && now - handedOver.atMs < HAND_OVER_MS) {
    const from = personName(handedOver.byName);
    const to = personName(party.host.name);
    news.push(
      <Banner
        body={
          party.isHost
            ? "You can skip songs now. All votes and songs are still here."
            : `${to} can skip songs now. All votes and songs are still here.`
        }
        key="host"
        title={party.isHost ? `${from} made you the host` : `${from} made ${to} the host`}
      >
        <View style={styles.faces}>
          <Avatar name={from} size={36} />
          <Icon name="arrow-right" size={18} />
          <Avatar name={to} size={36} uri={party.host.image} />
        </View>
      </Banner>,
    );
  }

  const arrived = party.members.filter(
    (member) => member.here && !member.isMe && !member.isHost && now - member.joinedAtMs < ARRIVAL_MS,
  );
  if (arrived.length > 0) {
    const here = party.members.filter((member) => member.here).length;
    news.push(
      <Banner
        body={
          party.isHost
            ? "Anyone in the room sees your fissa on their home screen. No code to share."
            : `${here} people are here now.`
        }
        key="arrived"
        title={`${listNames(arrived.map((member) => personName(member.name)))} walked in`}
      >
        <AvatarStack
          chip={false}
          people={arrived.map((member) => ({ uri: member.image, name: personName(member.name) }))}
          size={36}
        />
      </Banner>,
    );
  }

  return news.slice(0, 2);
}

const styles = StyleSheet.create({
  faces: { flexDirection: "row", alignItems: "center", gap: 10 },
});
