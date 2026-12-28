// Fissa's party themes (docs/steering/DESIGN.md). Every party has one, and
// every member sees the same one: it follows from the invite, so no device
// has to tell the others.

import { useMemo } from "react";

import { useParty } from "./party";

interface Theme {
  name: string;
  /** Text and subtle fills. */
  light: string;
  /** Primary actions, highlights, active states. */
  primary: string;
  /** The base background. */
  dark: string;
}

const themes: readonly Theme[] = [
  { name: "Pinkey", light: "#FFCAF7", primary: "#FF5FE5", dark: "#150423" },
  { name: "Orangy", light: "#FFC9C9", primary: "#FF5F5F", dark: "#1C0A00" },
  { name: "Greeny", light: "#CBFFE3", primary: "#5FFF95", dark: "#021600" },
  { name: "Blueey", light: "#CBF9FF", primary: "#5FB2FF", dark: "#001428" },
  { name: "Sunny", light: "#FFC9C9", primary: "#FFAD33", dark: "#241800" },
  { name: "Limey", light: "#FFFED9", primary: "#CCFF5F", dark: "#0B1A00" },
];

export interface Colors {
  background: string;
  surface: string;
  raised: string;
  line: string;
  text: string;
  muted: string;
  accent: string;
  onAccent: string;
  problem: string;
}

function colorsOf(theme: Theme): Colors {
  return {
    background: theme.dark,
    surface: "rgba(255, 255, 255, 0.06)",
    raised: "rgba(255, 255, 255, 0.12)",
    line: "rgba(255, 255, 255, 0.16)",
    text: theme.light,
    muted: `${theme.light}B3`,
    accent: theme.primary,
    onAccent: theme.dark,
    problem: "#FFB4A8",
  };
}

const palettes = themes.map(colorsOf);

/** The theme of a party, from the topic in its invite. Pinkey outside one. */
export function colorsFor(invite: string | null): Colors {
  const topic = invite?.split("-")[1] ?? "";
  const pick = Number.parseInt(topic.slice(0, 2), 16);
  return palettes[Number.isNaN(pick) ? 0 : pick % palettes.length] ?? palettes[0]!;
}

export function useColors(): Colors {
  return colorsFor(useParty()?.invite ?? null);
}

/** Styles that follow the party's theme. `make` must be a stable function. */
export function useStyles<T>(make: (color: Colors) => T): T {
  const color = useColors();
  return useMemo(() => make(color), [color, make]);
}

export const space = { xs: 4, s: 8, m: 16, l: 24, xl: 40 } as const;

/** From this width the party screen puts the queue beside what plays. */
export const WIDE = 900;
