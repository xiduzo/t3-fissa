// Keeps the Live Activity in step with the party. Besides showing the party
// outside the app, it keeps the party going: from iOS 26 an app with a Live
// Activity may use Bluetooth in the background as it does on the screen.

import { Asset } from "expo-asset";
import { File } from "expo-file-system";
import { addUserInteractionListener, widgetsDirectory } from "expo-widgets";
import * as fissa from "fissa-node";
import { useEffect } from "react";
import { AppState, Platform } from "react-native";

import { korea } from "@/components/Explicit";
import { colorsFor } from "@/lib/theme";

import PartyActivity, { type PartyActivityProps } from "./PartyActivity";

const logo = require("../../assets/images/spotify/full-logo-white.png") as number;
const nineteen = require("../../assets/images/spotify/19-badge-dark.png") as number;

/** Home finds out where to go: to the party, or why it did not start. */
const OPENS = "com.fissa://";

/** How long after a song's end its title may still stand there. */
const GRACE_MS = 15_000;

/**
 * With no song there is no end to go by. So the app says every few minutes
 * that it is there, and when iOS has stopped it that stops too.
 */
const PULSE_MS = 4 * 60_000;
const QUIET_MS = 10 * 60_000;

/** The widget extension reads files only from the folder it shares with the app. */
async function shared(picture: number, name: string): Promise<string> {
  if (widgetsDirectory === null) throw new Error("There is no folder to share with the widget.");
  const to = new File(widgetsDirectory, name);
  if (!to.exists) {
    const { localUri, uri } = await Asset.fromModule(picture).downloadAsync();
    await new File(localUri ?? uri).copy(to);
  }
  return to.uri;
}

let pictures: Promise<{ logo: string; nineteen: string }> | undefined;
function getPictures() {
  pictures ??= Promise.all([shared(logo, "spotify.png"), shared(nineteen, "nineteen.png")]).then(
    ([spotify, badge]) => ({ logo: spotify, nineteen: badge }),
    (error: unknown) => {
      pictures = undefined;
      throw error;
    },
  );
  return pictures;
}

type Party = NonNullable<fissa.Glance["party"]>;

/** Everything in a Live Activity together may take 4 KB. */
function short(text: string): string {
  return text.length <= 100 ? text : `${text.slice(0, 99)}…`;
}

function colors(): PartyActivityProps["color"] {
  let invite: string | null = null;
  try {
    invite = fissa.view().invite;
  } catch {
    // The node just stopped. The first theme will do.
  }
  const { background, accent, text } = colorsFor(invite);
  return { background, accent, text, muted: "#FFFFFFB0" };
}

async function propsOf({ name, people, playing, next }: Party): Promise<PartyActivityProps> {
  const files = await getPictures();
  return {
    name: name === "" ? "A fissa" : short(name),
    people,
    song:
      playing === null
        ? null
        : {
            name: short(playing.name),
            artists: short(playing.artists.join(", ")),
            startedAtMs: playing.startedAtMs,
            endsAtMs: playing.endsAtMs,
          },
    explicit: playing?.explicit === true ? (korea ? files.nineteen : "E") : null,
    next: next === null ? null : short([next.name, ...next.artists.slice(0, 1)].join(" · ")),
    logo: files.logo,
    canSync: Number.parseInt(String(Platform.Version), 10) >= 17,
    color: colors(),
  };
}

let glance: fissa.Glance | null = null;

async function show(): Promise<void> {
  // Nothing heard yet: one that runs from before stays as it is.
  if (glance === null) return;
  const { party } = glance;
  const [running, ...extra] = PartyActivity.getInstances();
  for (const one of extra) await one.end("immediate");
  if (party === null || party.over) {
    await running?.end("immediate");
    return;
  }
  const props = await propsOf(party);
  // By the song's end and not by when the music stops: a phone that sleeps
  // through a change of song shows the wrong one from then on.
  const old = new Date(party.playing === null ? Date.now() + QUIET_MS : party.playing.endsAtMs + GRACE_MS);
  if (running !== undefined) {
    await running.update(props, old);
  } else if (AppState.currentState === "active") {
    // iOS lets an app start one only while it is on the screen.
    PartyActivity.start(props, OPENS, old);
  }
}

// One at a time, or two that overlap would both start one.
let turn = Promise.resolve();
function draw(): void {
  turn = turn.then(show).catch((error: unknown) => {
    // Turned off in the phone's settings, or a device without them. The
    // party goes on as well as it can.
    if (__DEV__) console.log("No Live Activity:", error);
  });
}

function follow(): () => void {
  const heard = fissa.onGlance((next) => {
    glance = next;
    draw();
  });
  // Back in the app: iOS ends one after eight hours, and this starts anew.
  const back = AppState.addEventListener("change", (state) => {
    if (state === "active") draw();
  });
  // The native side does the waking (Outside.swift). This shows that it
  // did, also when nothing changed in the meantime.
  const pressed = addUserInteractionListener(({ target }) => {
    if (target === "sync") draw();
  });
  const pulse = setInterval(() => {
    if (glance?.party?.playing === null) draw();
  }, PULSE_MS);
  return () => {
    heard.remove();
    back.remove();
    pressed.remove();
    clearInterval(pulse);
  };
}

/** Call it once, in the root layout. */
export function useLiveParty(): void {
  useEffect(follow, []);
}
