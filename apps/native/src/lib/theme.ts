// Fissa's design tokens (docs/steering/DESIGN.md). Every party has one of
// six themes, and every member sees the same one: it follows from the
// invite, so no device has to tell the others.

import { useMemo } from "react";
import { useWindowDimensions } from "react-native";

import { useParty } from "./party";

interface Theme {
  name: string;
  /** Text, and the fill of light cards and sheets. */
  light: string;
  /** Primary actions, highlights, active states. */
  primary: string;
  /** The background. */
  dark: string;
  /** Cover placeholders and hero cards run from `primary`-ish to this. */
  gradient: readonly [string, string];
}

const themes: readonly Theme[] = [
  { name: "Pinkey", light: "#FFCAF7", primary: "#FF5FE5", dark: "#150423", gradient: ["#FF5FE5", "#FF5F72"] },
  { name: "Orangy", light: "#FFC9C9", primary: "#FF5F5F", dark: "#1C0A00", gradient: ["#FF5F5F", "#FF995F"] },
  { name: "Greeny", light: "#CBFFE3", primary: "#5FFF95", dark: "#021600", gradient: ["#5FFF95", "#5FFFEC"] },
  { name: "Blueey", light: "#CBF9FF", primary: "#5FB2FF", dark: "#001428", gradient: ["#5FB2FF", "#18FFF1"] },
  { name: "Sunny", light: "#FFC9C9", primary: "#FFAD33", dark: "#241800", gradient: ["#FFBF5F", "#DFFF5F"] },
  { name: "Limey", light: "#FFFED9", primary: "#CCFF5F", dark: "#0B1A00", gradient: ["#FFF95F", "#BCFF4E"] },
];

export interface Colors {
  /** The screen: the theme's 900. */
  background: string;
  /** A card on the screen. */
  surface: string;
  /** A chip, an input, the active tab: one step above a card. */
  raised: string;
  /** Hairlines and card borders. */
  line: string;
  /** Main text: the theme's 100. */
  text: string;
  /** Second lines. */
  muted: string;
  /** Captions, placeholders, section labels, idle icons. */
  faint: string;
  /** The theme's 500. */
  accent: string;
  /** Text and icons on `accent` and on `light`: the theme's 900. */
  onAccent: string;
  /** A row or card that is the member's own. */
  tint: string;
  tintLine: string;
  /** Light cards and sheets: the theme's 100. */
  light: string;
  onLight: string;
  onLightMuted: string;
  lineOnLight: string;
  /** The floating tab bar: opaque, a little lighter than the screen. */
  bar: string;
  /** Behind a sheet. */
  scrim: string;
  /** Cover placeholders and hero cards. */
  gradient: readonly [string, string];
  problem: string;
  problemTint: string;
  problemLine: string;
  /** Something is pending: a vote saved while offline. */
  warning: string;
  ok: string;
}

function channel(hex: string, at: number): number {
  return Number.parseInt(hex.slice(at, at + 2), 16);
}

/** `amount` of `over` laid on `base`, as an opaque colour. */
function mix(base: string, over: string, amount: number): string {
  const part = (at: number) =>
    Math.round(channel(base, at) + (channel(over, at) - channel(base, at)) * amount)
      .toString(16)
      .padStart(2, "0");
  return `#${part(1)}${part(3)}${part(5)}`.toUpperCase();
}

function colorsOf(theme: Theme): Colors {
  return {
    background: theme.dark,
    surface: "#FFFFFF0A",
    raised: "#FFFFFF14",
    line: "#FFFFFF14",
    text: theme.light,
    muted: "#FFFFFF90",
    faint: "#FFFFFF70",
    accent: theme.primary,
    onAccent: theme.dark,
    tint: `${theme.primary}1F`,
    tintLine: `${theme.primary}60`,
    light: theme.light,
    onLight: theme.dark,
    onLightMuted: `${theme.dark}B0`,
    lineOnLight: `${theme.dark}20`,
    bar: mix(theme.dark, theme.primary, 0.09),
    scrim: "#000000A0",
    gradient: theme.gradient,
    problem: "#FF5F72",
    problemTint: "#FF5F7222",
    problemLine: "#FF5F7280",
    warning: "#FFAD33",
    ok: "#5FFF95",
  };
}

const palettes = themes.map(colorsOf);

/** The theme of a party, from the topic in its invite. Pinkey outside one. */
export function colorsFor(invite: string | null): Colors {
  const topic = invite?.split("-")[1] ?? "";
  const pick = Number.parseInt(topic.slice(0, 2), 16);
  return palettes[Number.isNaN(pick) ? 0 : pick % palettes.length] ?? palettes[0]!;
}

/** Every theme, for the gallery. */
export const allColors: readonly { name: string; color: Colors }[] = themes.map((theme, at) => ({
  name: theme.name,
  color: palettes[at]!,
}));

export function useColors(): Colors {
  return colorsFor(useParty()?.invite ?? null);
}

/** Styles that follow the party's theme. `make` must be a stable function. */
export function useStyles<T>(make: (color: Colors) => T): T {
  const color = useColors();
  return useMemo(() => make(color), [color, make]);
}

/** A CSS gradient for `backgroundImage`, top-left to bottom-right. */
export function gradient(color: Colors): string {
  return `linear-gradient(135deg, ${color.gradient[0]}, ${color.gradient[1]})`;
}

export const space = { xs: 4, s: 8, m: 16, l: 24, xl: 40 } as const;

export const radius = {
  /** Small covers. */
  s: 10,
  /** Inputs, large covers. */
  m: 14,
  /** Rows, warning banners. */
  l: 16,
  /** Cards. */
  xl: 20,
  /** The now-playing card, hero cards. */
  xxl: 24,
  /** The top of a sheet. */
  sheet: 32,
  pill: 999,
} as const;

/** Inter, one family name per weight: Android does not pick by `fontWeight`. */
export const font = {
  regular: "Inter_400Regular",
  medium: "Inter_500Medium",
  semibold: "Inter_600SemiBold",
  bold: "Inter_700Bold",
} as const;

/** The type scale. Spread one into a text style. */
export const type = {
  /** Screen and sheet titles. */
  display: { fontFamily: font.bold, fontSize: 28, lineHeight: 34 },
  /** The party's name. */
  title: { fontFamily: font.bold, fontSize: 26, lineHeight: 31 },
  /** What plays now. */
  headline: { fontFamily: font.bold, fontSize: 22, lineHeight: 27 },
  /** Section heads: "Up next". */
  heading: { fontFamily: font.bold, fontSize: 20, lineHeight: 24 },
  /** Card titles. */
  subhead: { fontFamily: font.bold, fontSize: 18, lineHeight: 22 },
  /** Large buttons. */
  button: { fontFamily: font.bold, fontSize: 17, lineHeight: 21 },
  /** Names in a list. */
  item: { fontFamily: font.bold, fontSize: 15, lineHeight: 18 },
  /** Labels of settings. */
  label: { fontFamily: font.medium, fontSize: 15, lineHeight: 18 },
  body: { fontFamily: font.regular, fontSize: 15, lineHeight: 20 },
  /** Tabs, small buttons, scores. */
  strong: { fontFamily: font.bold, fontSize: 14, lineHeight: 17 },
  /** Second lines under a title. */
  small: { fontFamily: font.regular, fontSize: 13, lineHeight: 17 },
  /** Second lines in a list. */
  caption: { fontFamily: font.regular, fontSize: 12, lineHeight: 15 },
  captionStrong: { fontFamily: font.bold, fontSize: 12, lineHeight: 15 },
  /** Section labels, in capitals. */
  overline: { fontFamily: font.bold, fontSize: 11, lineHeight: 13, letterSpacing: 0.4 },
} as const;

export type TypeVariant = keyof typeof type;

/**
 * How wide a screen's content gets: a column a thumb could cross. On a tablet
 * or a Mac it sits in the middle of the window.
 */
export const COLUMN = 560;

/** How wide the Queue tab gets with the queue beside what plays. */
export const WIDE = 900;

/** The smallest window that counts as wide. An 8-inch tablet upright is 744 wide; a phone on its side is under 500 high. */
const ROOMY = { width: 700, height: 600 } as const;

/**
 * True on a tablet and in a large window. The Queue tab then puts the queue
 * beside what plays, and a modal screen is a form sheet. A phone is never
 * wide: on its side it has the width but not the height.
 */
export function useWide(): boolean {
  const { width, height } = useWindowDimensions();
  return width >= ROOMY.width && height >= ROOMY.height;
}
