// The Add tab has a stack of its own, so that it gets the platform's header
// and, in it, the platform's search bar.

import { Stack } from "expo-router";
import { Platform } from "react-native";

import { font, useColors } from "@/lib/theme";

export default function AddLayout() {
  const color = useColors();
  return (
    <Stack
      screenOptions={{
        title: "Add songs",
        headerStyle: { backgroundColor: color.background },
        headerShadowVisible: false,
        headerTitleStyle: { color: color.text, fontFamily: font.bold },
        // iOS keeps its own tint: a coloured one fills the glass of a header button.
        headerTintColor: Platform.OS === "ios" ? undefined : color.text,
        contentStyle: { backgroundColor: color.background },
      }}
    />
  );
}
