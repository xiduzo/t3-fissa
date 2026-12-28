import {
  Inter_400Regular,
  Inter_500Medium,
  Inter_600SemiBold,
  Inter_700Bold,
  useFonts,
} from "@expo-google-fonts/inter";
import { Stack } from "expo-router";
import { StatusBar } from "expo-status-bar";
import { useEffect } from "react";

import { iconFont } from "@/components/Icon";
import { startNode } from "@/lib/party";
import { restore } from "@/lib/spotify";
import { useColors } from "@/lib/theme";

export default function Layout() {
  const color = useColors();
  const [loaded, failed] = useFonts({
    Inter_400Regular,
    Inter_500Medium,
    Inter_600SemiBold,
    Inter_700Bold,
    ...iconFont,
  });
  useEffect(() => {
    // The home screen shows why when the node cannot start.
    void startNode()
      .then(restore)
      .catch(() => undefined);
  }, []);

  // Text would jump from the system font to Inter. If the fonts cannot be
  // read, the app is still usable in the system font.
  if (!loaded && failed === null) return null;

  return (
    <>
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
        <Stack.Screen name="name" />
        <Stack.Screen name="join" />
        <Stack.Screen name="speaker" options={{ presentation: "modal" }} />
        <Stack.Screen name="invite" options={{ presentation: "modal" }} />
        {/* In a party. The three tabs swap without an animation. */}
        <Stack.Screen name="party" options={{ gestureEnabled: false, animation: "none" }} />
        <Stack.Screen name="people" options={{ gestureEnabled: false, animation: "none" }} />
        <Stack.Screen name="rules" options={{ gestureEnabled: false, animation: "none" }} />
        <Stack.Screen name="add" options={{ presentation: "modal" }} />
        <Stack.Screen name="songs" />
        <Stack.Screen name="points" />
        <Stack.Screen name="wrap-up" options={{ presentation: "modal" }} />
        <Stack.Screen name="recap" options={{ gestureEnabled: false }} />
        <Stack.Screen name="gallery" />
      </Stack>
    </>
  );
}
