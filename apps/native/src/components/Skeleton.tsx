import { useEffect, useRef } from "react";
import { Animated, type DimensionValue } from "react-native";

import { useColors } from "@/lib/theme";

interface Props {
  /** Default: the full width. */
  width?: DimensionValue;
  height: number;
  /** Default: half the height, a rounded line. */
  radius?: number;
}

/** A grey shape that stands where something is still loading. */
export function Skeleton({ width = "100%", height, radius = height / 2 }: Props) {
  const color = useColors();
  const pulse = useRef(new Animated.Value(0.5)).current;
  useEffect(() => {
    const loop = Animated.loop(
      Animated.sequence([
        Animated.timing(pulse, { toValue: 1, duration: 700, useNativeDriver: true }),
        Animated.timing(pulse, { toValue: 0.5, duration: 700, useNativeDriver: true }),
      ]),
    );
    loop.start();
    return () => loop.stop();
  }, [pulse]);
  return (
    <Animated.View
      accessibilityElementsHidden
      importantForAccessibility="no-hide-descendants"
      style={{ width, height, borderRadius: radius, backgroundColor: color.raised, opacity: pulse }}
    />
  );
}
