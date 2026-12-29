import { BottomSheet, RNHostView } from "@expo/ui";
import type { ReactNode } from "react";
import { Platform, StyleSheet, View } from "react-native";

import { space, useColors } from "@/lib/theme";

import { OnLight } from "./Surface";
import { Text } from "./Text";

interface Props {
  visible: boolean;
  /** Called when the member swipes the sheet down, taps outside it or presses back. */
  onClose: () => void;
  title?: string;
  /** A line under the title. */
  body?: string;
  children?: ReactNode;
  /**
   * `light`: the theme's light colour, for a question to answer ("Heading
   * home?"). `dark`: a raised dark panel, for actions on a track.
   */
  tone?: "light" | "dark";
}

/** The platform's bottom sheet, as tall as what is in it. */
export function Sheet({ visible, onClose, title, body, children, tone = "light" }: Props) {
  const color = useColors();
  const light = tone === "light";
  // The sheet is the platform's own tree. Without a host in it, what is
  // drawn there by React Native shows but does not answer a touch.
  const content = (
    <RNHostView matchContents={{ vertical: true }}>
      <View style={styles.content}>
        {title !== undefined && <Text variant="display">{title}</Text>}
        {body !== undefined && <Text tone="muted">{body}</Text>}
        {children}
      </View>
    </RNHostView>
  );
  return (
    <BottomSheet
      containerColor={light ? color.light : color.bar}
      contentPadding={0}
      isPresented={visible}
      onDismiss={onClose}
    >
      {light ? <OnLight>{content}</OnLight> : content}
    </BottomSheet>
  );
}

const styles = StyleSheet.create({
  // The padding is here, not on the sheet: the sheet lays its content out at full width.
  content: {
    gap: 18,
    paddingHorizontal: space.l,
    // iOS draws the grabber over the content; Android gives its handle a row of its own.
    paddingTop: Platform.OS === "ios" ? space.l + space.s : space.s,
    paddingBottom: space.xl,
  },
});
