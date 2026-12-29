import type { ReactNode } from "react";
import { Platform, ScrollView, StyleSheet, View } from "react-native";
import { useSafeAreaInsets } from "react-native-safe-area-context";

import { COLUMN, space, useColors, WIDE } from "@/lib/theme";

import { OnLight } from "./Surface";

interface Props {
  children: ReactNode;
  /** Lets the content scroll. Default false: the content fills the screen. */
  scroll?: boolean;
  /** Stays at the bottom, above the home indicator: a main button, the tab bar. */
  footer?: ReactNode;
  /**
   * News that stays at the bottom, on the theme's light colour from edge to
   * edge: "2 songs added". It runs on behind the home indicator, but stops above
   * the tab bar: the light labels in its glass cannot be read on a light colour.
   */
  bar?: ReactNode;
  /** Side padding of 24 and a gap of 24 between children. Default true. */
  padded?: boolean;
  /** Space between children when `padded`. Default 24. */
  gap?: number;
  /**
   * The screen is one of a party's tabs. The tab bar keeps the content clear
   * of the bottom itself: on iOS a list scrolls under the bar.
   */
  tabbed?: boolean;
  /** The screen has the platform's header above it, which keeps it clear of the top. */
  headed?: boolean;
  /**
   * Lets the content grow to `WIDE`, for the Queue tab's two columns. Default
   * false: the content, the footer and the bar stay one column of `COLUMN`,
   * in the middle of a tablet or a Mac window.
   */
  wide?: boolean;
}

/** A full screen in the party's theme, clear of the notch and home indicator. */
export function Screen({
  children,
  scroll = false,
  footer,
  bar,
  padded = true,
  gap = space.l,
  tabbed = false,
  headed = false,
  wide = false,
}: Props) {
  const color = useColors();
  const inset = useSafeAreaInsets();
  // On iOS the tab bar floats over the screen and is part of the inset. On Android it has its own place.
  const under = tabbed && Platform.OS !== "ios" ? 0 : inset.bottom;
  const width = wide ? styles.wide : styles.column;
  const content = [width, padded && { paddingHorizontal: space.l, gap }];
  return (
    <View
      style={[
        styles.screen,
        {
          backgroundColor: color.background,
          paddingTop: headed ? 0 : inset.top + space.s,
          paddingBottom: tabbed || bar != null ? 0 : inset.bottom,
        },
      ]}
    >
      {scroll ? (
        <ScrollView
          contentContainerStyle={[content, styles.scrolled]}
          // Under a header, iOS keeps the content clear of it and lets it scroll beneath.
          contentInsetAdjustmentBehavior={headed ? "automatic" : "never"}
          keyboardShouldPersistTaps="handled"
          showsVerticalScrollIndicator={false}
          style={styles.fill}
        >
          {children}
        </ScrollView>
      ) : (
        <View style={[styles.fill, content]}>{children}</View>
      )}
      {footer !== undefined && <View style={[width, styles.footer]}>{footer}</View>}
      {bar != null && (
        <OnLight>
          <View style={[{ backgroundColor: color.light }, tabbed ? { marginBottom: under === 0 ? 0 : under + space.s } : { paddingBottom: under }]}>
            <View accessibilityLiveRegion="polite" style={[width, styles.bar]}>
              {bar}
            </View>
          </View>
        </OnLight>
      )}
    </View>
  );
}

const styles = StyleSheet.create({
  screen: { flex: 1 },
  fill: { flex: 1 },
  // The side padding of 24 is inside these widths.
  column: { width: "100%", maxWidth: COLUMN + 2 * space.l, alignSelf: "center" },
  wide: { width: "100%", maxWidth: WIDE, alignSelf: "center" },
  scrolled: { paddingBottom: space.l },
  bar: {
    flexDirection: "row",
    alignItems: "center",
    gap: space.m,
    paddingHorizontal: space.l,
    paddingVertical: space.m,
  },
  footer: {
    paddingHorizontal: space.l,
    paddingTop: space.s,
    paddingBottom: space.s,
    gap: space.m,
  },
});
