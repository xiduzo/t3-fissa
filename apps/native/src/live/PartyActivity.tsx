// The party outside the app: the Live Activity on the lock screen and in the
// Dynamic Island.
//
// The function below does not run in the app. Its text goes to the widget
// extension, which runs it without React and without anything that stands
// outside of it. So every name it uses, apart from Expo UI's, is declared in
// it or comes in through its props.

import { Button, HStack, Image, ProgressView, Spacer, Text, VStack } from "@expo/ui/swift-ui";
import {
  accessibilityLabel,
  activityBackgroundTint,
  aspectRatio,
  buttonStyle,
  controlSize,
  dynamicTypeSize,
  fixedSize,
  font,
  foregroundStyle,
  frame,
  layoutPriority,
  lineLimit,
  monospacedDigit,
  multilineTextAlignment,
  padding,
  resizable,
  tint,
} from "@expo/ui/swift-ui/modifiers";
import { createLiveActivity, type LiveActivityEnvironment } from "expo-widgets";

/** All of it together has to stay under 4 KB: Apple's limit. */
export interface PartyActivityProps {
  name: string;
  people: number;
  song: { name: string; artists: string; startedAtMs: number; endsAtMs: number } | null;
  /** The mark after an explicit song's name: "E", or the file of the "19" badge. */
  explicit: string | null;
  /** The song after this one, with its artists. */
  next: string | null;
  /** The file of Spotify's logo. */
  logo: string;
  /** A button in a Live Activity needs iOS 17. */
  canSync: boolean;
  color: { background: string; accent: string; text: string; muted: string };
}

const PartyActivity = (props: PartyActivityProps, environment: LiveActivityEnvironment) => {
  "widget";

  const { color, song } = props;
  // iOS stopped the app, and what is written here is no longer what plays.
  const old = environment.isStale === true;
  const plays = old ? null : song;

  const small = font({ textStyle: "caption", weight: "medium" });
  // iOS cuts off what is higher than 160 points, so the text grows with the
  // phone's text size only as far as everything still fits.
  const cap = dynamicTypeSize({ max: "xLarge" });
  const quiet = foregroundStyle(color.muted);
  const bright = foregroundStyle(color.text);

  const title = old ? "Fissa is asleep" : plays === null ? "Nothing is playing" : plays.name;
  const under = old
    ? "Tap to catch up with the party."
    : plays === null
      ? "Tap to add a song."
      : plays.artists;
  const symbol = old ? "moon.zzz.fill" : plays === null ? "music.note.list" : "music.note";

  const people = (
    <HStack spacing={3} modifiers={[layoutPriority(1), accessibilityLabel(`${props.people} here`)]}>
      <Image systemName="person.2.fill" size={11} color={color.muted} />
      <Text modifiers={[small, quiet, monospacedDigit()]}>{String(props.people)}</Text>
    </HStack>
  );

  // Spotify's own logo goes with its song titles: whole, white and at least
  // 70 wide, with half the icon's height clear around it.
  const logo =
    plays === null ? null : (
      <Image
        uiImage={props.logo}
        modifiers={[
          resizable(),
          aspectRatio({ ratio: 480 / 131, contentMode: "fit" }),
          frame({ width: 78, height: 21 }),
          accessibilityLabel("Spotify"),
        ]}
      />
    );

  const mark =
    plays === null || props.explicit === null ? null : props.explicit === "E" ? (
      <Image systemName="e.square.fill" size={13} color={color.muted} modifiers={[accessibilityLabel("Explicit")]} />
    ) : (
      <Image
        uiImage={props.explicit}
        modifiers={[resizable(), frame({ width: 16, height: 16 }), accessibilityLabel("Explicit, for 19 and older")]}
      />
    );

  const words = (
    <VStack alignment="leading" spacing={1}>
      <HStack spacing={5}>
        <Text modifiers={[font({ textStyle: "headline" }), bright, lineLimit(1)]}>{title}</Text>
        {mark}
      </HStack>
      <Text modifiers={[font({ textStyle: "subheadline" }), quiet, lineLimit(1)]}>{under}</Text>
    </VStack>
  );

  // The bar and the clock under it run by themselves, so a song costs one
  // update and not one for each second.
  const bar =
    plays === null ? null : (
      <ProgressView
        countsDown={false}
        timerInterval={{ lower: new Date(plays.startedAtMs), upper: new Date(plays.endsAtMs) }}
        modifiers={[tint(color.accent), font({ textStyle: "caption2" }), quiet]}
      />
    );

  const next =
    plays === null ? null : (
      <Text modifiers={[small, quiet, lineLimit(1)]}>
        {props.next === null ? "Nothing is next. Tap to add a song." : `Next: ${props.next}`}
      </Text>
    );

  // Wakes the app without opening it. `target` is what the app listens for.
  const sync = props.canSync ? (
    <Button
      label="Sync now"
      target="sync"
      modifiers={[
        buttonStyle("bordered"),
        controlSize("small"),
        tint(color.accent),
        // A long title gives way, not the button.
        fixedSize(),
        layoutPriority(1),
        cap,
      ]}
    />
  ) : null;

  const icon = <Image systemName={symbol} size={15} color={color.accent} />;

  return {
    banner: (
      <VStack
        alignment="leading"
        spacing={8}
        modifiers={[padding({ horizontal: 16, vertical: 12 }), activityBackgroundTint(color.background), cap]}
      >
        <HStack spacing={8} modifiers={[frame({ height: 22 })]}>
          <Text modifiers={[small, foregroundStyle(color.accent), lineLimit(1)]}>{props.name}</Text>
          {old ? null : people}
          <Spacer />
          {logo}
        </HStack>
        <HStack spacing={10}>
          {words}
          <Spacer />
          {sync}
        </HStack>
        {bar}
        {next}
      </VStack>
    ),
    // On a watch and in a car.
    bannerSmall: (
      <VStack
        alignment="leading"
        spacing={4}
        modifiers={[padding({ all: 8 }), activityBackgroundTint(color.background)]}
      >
        {words}
        {logo}
      </VStack>
    ),
    // No song title in these two, so they need no logo.
    compactLeading: icon,
    compactTrailing:
      plays === null ? (
        <Text modifiers={[small, foregroundStyle(color.accent)]}>{old ? "Sync" : String(props.people)}</Text>
      ) : (
        <Text
          countsDown
          timerInterval={{ lower: new Date(plays.startedAtMs), upper: new Date(plays.endsAtMs) }}
          modifiers={[
            small,
            monospacedDigit(),
            foregroundStyle(color.accent),
            multilineTextAlignment("trailing"),
            // A running clock takes all the room it is given.
            frame({ width: 42, alignment: "trailing" }),
          ]}
        />
      ),
    minimal: icon,
    // Beside the camera, where the corners are far away.
    expandedLeading: (
      <HStack spacing={6} modifiers={[padding({ leading: 6 }), frame({ height: 22 }), cap]}>
        <Text modifiers={[small, foregroundStyle(color.accent), lineLimit(1)]}>{props.name}</Text>
        {old ? null : people}
      </HStack>
    ),
    expandedTrailing: <HStack modifiers={[padding({ trailing: 6 }), frame({ height: 22 })]}>{logo}</HStack>,
    expandedBottom: (
      <VStack alignment="leading" spacing={5} modifiers={[padding({ horizontal: 6 }), cap]}>
        <HStack spacing={10}>
          {words}
          <Spacer />
          {sync}
        </HStack>
        {bar}
        {/* The corner of the island bends in here. */}
        {next === null ? null : <HStack modifiers={[padding({ horizontal: 10, bottom: 4 })]}>{next}</HStack>}
      </VStack>
    ),
  };
};

export default createLiveActivity("PartyActivity", PartyActivity);
