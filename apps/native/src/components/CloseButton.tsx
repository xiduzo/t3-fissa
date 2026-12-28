import { Stack } from "expo-router";
import { Platform } from "react-native";

/**
 * The way out of a screen that slides up over the party. On iOS that is a
 * Close button in the header. On Android the header has its back arrow.
 */
export function CloseButton({ onPress }: { onPress: () => void }) {
  if (Platform.OS !== "ios") {
    return null;
  }
  return (
    <Stack.Toolbar placement="left">
      <Stack.Toolbar.Button accessibilityLabel="Close" icon="xmark" onPress={onPress} />
    </Stack.Toolbar>
  );
}
