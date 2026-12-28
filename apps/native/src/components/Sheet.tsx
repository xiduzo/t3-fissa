import { type ReactNode, useEffect, useRef } from "react";
import { Animated, KeyboardAvoidingView, Modal, Pressable, StyleSheet } from "react-native";
import { useSafeAreaInsets } from "react-native-safe-area-context";

import { radius, space, useColors, WIDE } from "@/lib/theme";

import { OnLight } from "./Surface";
import { Text } from "./Text";

interface Props {
  visible: boolean;
  /** Called when the member taps outside the sheet or presses back. */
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

/** A panel that slides up from the bottom, over a dimmed screen. */
export function Sheet({ visible, onClose, title, body, children, tone = "light" }: Props) {
  const color = useColors();
  const inset = useSafeAreaInsets();
  const slide = useRef(new Animated.Value(0)).current;
  useEffect(() => {
    if (visible) {
      slide.setValue(0);
      Animated.timing(slide, { toValue: 1, duration: 220, useNativeDriver: true }).start();
    }
  }, [visible, slide]);

  const light = tone === "light";
  const panel = (
    <Animated.View
      accessibilityViewIsModal
      style={[
        styles.panel,
        {
          backgroundColor: light ? color.light : color.bar,
          paddingBottom: Math.max(inset.bottom, space.s) + space.l,
          transform: [{ translateY: slide.interpolate({ inputRange: [0, 1], outputRange: [320, 0] }) }],
        },
      ]}
    >
      {title !== undefined && <Text variant="display">{title}</Text>}
      {body !== undefined && <Text tone="muted">{body}</Text>}
      {children}
    </Animated.View>
  );

  return (
    <Modal animationType="fade" onRequestClose={onClose} statusBarTranslucent transparent visible={visible}>
      {/* A sheet with a text field stays above the keyboard. */}
      <KeyboardAvoidingView behavior="padding" style={[styles.fill, { backgroundColor: color.scrim }]}>
        <Pressable accessibilityLabel="Close" accessibilityRole="button" onPress={onClose} style={styles.fill} />
        {light ? <OnLight>{panel}</OnLight> : panel}
      </KeyboardAvoidingView>
    </Modal>
  );
}

const styles = StyleSheet.create({
  fill: { flex: 1 },
  panel: {
    width: "100%",
    maxWidth: WIDE,
    alignSelf: "center",
    borderTopLeftRadius: radius.sheet,
    borderTopRightRadius: radius.sheet,
    paddingTop: 28,
    paddingHorizontal: space.l,
    gap: 18,
  },
});
