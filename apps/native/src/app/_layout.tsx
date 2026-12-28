import { Stack } from "expo-router";
import { StatusBar } from "expo-status-bar";
import { useEffect } from "react";

import { startNode } from "@/lib/party";
import { restore } from "@/lib/spotify";
import { useColors } from "@/lib/theme";

export default function Layout() {
  const color = useColors();
  useEffect(() => {
    // The home screen shows why when the node cannot start.
    void startNode()
      .then(restore)
      .catch(() => undefined);
  }, []);

  return (
    <>
      <StatusBar style="light" />
      <Stack
        screenOptions={{
          headerShown: false,
          contentStyle: { backgroundColor: color.background },
        }}
      >
        <Stack.Screen name="index" />
        <Stack.Screen name="join" />
        <Stack.Screen name="party" options={{ gestureEnabled: false }} />
        <Stack.Screen name="search" options={{ presentation: "modal" }} />
        <Stack.Screen name="invite" options={{ presentation: "modal" }} />
      </Stack>
    </>
  );
}
