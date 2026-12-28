import type { ReactNode } from "react";
import { ScrollView, StyleSheet, View } from "react-native";
import { useSafeAreaInsets } from "react-native-safe-area-context";

import { space, useColors, WIDE } from "@/lib/theme";

interface Props {
  children: ReactNode;
  /** Lets the content scroll. Default false: the content fills the screen. */
  scroll?: boolean;
  /** Stays at the bottom, above the home indicator: a main button, the tab bar. */
  footer?: ReactNode;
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
}

/** A full screen in the party's theme, clear of the notch and home indicator. */
export function Screen({ children, scroll = false, footer, padded = true, gap = space.l, tabbed = false, headed = false }: Props) {
  const color = useColors();
  const inset = useSafeAreaInsets();
  const content = [styles.content, padded && { paddingHorizontal: space.l, gap }];
  return (
    <View
      style={[
        styles.screen,
        {
          backgroundColor: color.background,
          paddingTop: headed ? 0 : inset.top + space.s,
          paddingBottom: tabbed ? 0 : inset.bottom,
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
      {footer !== undefined && <View style={styles.footer}>{footer}</View>}
    </View>
  );
}

const styles = StyleSheet.create({
  screen: { flex: 1 },
  fill: { flex: 1 },
  content: { width: "100%", maxWidth: WIDE, alignSelf: "center" },
  scrolled: { paddingBottom: space.l },
  footer: {
    width: "100%",
    maxWidth: WIDE,
    alignSelf: "center",
    paddingHorizontal: space.l,
    paddingTop: space.s,
    paddingBottom: space.s,
    gap: space.m,
  },
});
