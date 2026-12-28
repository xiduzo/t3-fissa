import { BottomSheet } from "@expo/ui";
import type { ReactNode } from "react";
import { StyleSheet, View } from "react-native";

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
  const content = (
    <View style={styles.content}>
      {title !== undefined && <Text variant="display">{title}</Text>}
      {body !== undefined && <Text tone="muted">{body}</Text>}
      {children}
    </View>
  );
  return (
    <BottomSheet
      containerColor={light ? color.light : color.bar}
      contentPadding={{ top: space.m, bottom: space.l, left: space.l, right: space.l }}
      isPresented={visible}
      onDismiss={onClose}
    >
      {light ? <OnLight>{content}</OnLight> : content}
    </BottomSheet>
  );
}

const styles = StyleSheet.create({
  content: { gap: 18 },
});
