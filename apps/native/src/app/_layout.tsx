import {
  Inter_400Regular,
  Inter_500Medium,
  Inter_600SemiBold,
  Inter_700Bold,
  useFonts,
} from "@expo-google-fonts/inter";
import { DarkTheme, Stack, ThemeProvider } from "expo-router";
import { StatusBar } from "expo-status-bar";
import { useEffect } from "react";
import { Appearance, Platform } from "react-native";

import { Asker } from "@/components/Asker";
import { iconFont } from "@/lib/iconFont";
import { afterStart, startNode } from "@/lib/party";
import { restore } from "@/lib/spotify";
import { useColors, useWide } from "@/lib/theme";
import { useLiveParty } from "@/live/useLiveParty";

// Fissa is dark in every theme. The platform's own parts follow: the header's
// buttons, menus, alerts, the keyboard.
Appearance.setColorScheme("dark");

export default function Layout() {
  const color = useColors();
  const wide = useWide();
  const [loaded, failed] = useFonts({
    Inter_400Regular,
    Inter_500Medium,
    Inter_600SemiBold,
    Inter_700Bold,
    ...iconFont,
  });
  useLiveParty();
  useEffect(() => {
    // The home screen shows why when the node cannot start.
    afterStart(restore);
    void startNode().catch(() => undefined);
  }, []);

  // Text would jump from the system font to Inter. If the fonts cannot be
  // read, the app is still usable in the system font.
  if (!loaded && failed === null) return null;

  // The platform's header, with its own back button and no title: a screen
  // says what it is in its content.
  const header = {
    headerShown: true,
    title: "",
    headerStyle: { backgroundColor: color.background },
    headerShadowVisible: false,
    // iOS keeps its own tint: a coloured one fills the glass of a header button.
    headerTintColor: Platform.OS === "ios" ? undefined : color.text,
    headerBackButtonDisplayMode: "minimal",
  } as const;

  // On an iPad or a Mac a modal screen with a header is the platform's form
  // sheet: a panel in the middle of the window. On a phone it is a page that
  // slides up.
  // Android keeps the page: its form sheet is a bottom sheet, not looked at yet.
  const modal = wide && Platform.OS === "ios" ? "formSheet" : "modal";

  const theme = {
    ...DarkTheme,
    colors: {
      ...DarkTheme.colors,
      primary: color.accent,
      background: color.background,
      card: color.background,
      text: color.text,
      border: color.background,
    },
  };

  return (
    // A dark theme, or iOS draws the header's glass, buttons and search field for a light screen.
    <ThemeProvider value={theme}>
      <StatusBar style="light" />
      <Stack
        screenOptions={{
          headerShown: false,
          contentStyle: { backgroundColor: color.background },
        }}
      >
        {/* Before a party: the home screen, first launch, joining, starting. */}
        <Stack.Screen name="index" />
        <Stack.Screen name="welcome" />
        <Stack.Screen name="name" options={header} />
        <Stack.Screen name="join" options={header} />
        <Stack.Screen name="speaker" options={{ ...header, presentation: modal }} />
        <Stack.Screen name="invite" options={{ ...header, presentation: modal }} />
        {/* In a party: the queue, adding songs and the settings are tabs. */}
        <Stack.Screen name="(party)" options={{ gestureEnabled: false }} />
        <Stack.Screen name="people" options={header} />
        <Stack.Screen name="songs" options={header} />
        <Stack.Screen name="points" options={header} />
        {/* Not a form sheet: without a header its scrolling content does not show in one (react-native-screens 4.31). */}
        <Stack.Screen name="wrap-up" options={{ presentation: "modal" }} />
        <Stack.Screen name="recap" options={{ gestureEnabled: false }} />
        <Stack.Screen name="gallery" />
      </Stack>
      <Asker />
    </ThemeProvider>
  );
}
