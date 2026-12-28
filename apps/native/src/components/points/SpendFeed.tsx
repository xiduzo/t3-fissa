import type { Spend } from "fissa-node";
import { FlatList, StyleSheet, View } from "react-native";

import { EmptyState } from "@/components/EmptyState";
import { Icon } from "@/components/Icon";
import { Text } from "@/components/Text";
import { timeOfDay } from "@/lib/format";
import { space, useColors } from "@/lib/theme";

import { buyWords, points, spendLine } from "./words";

/** What members spent tonight, newest first. Everyone sees every spend. */
export function SpendFeed({ spends }: { spends: readonly Spend[] }) {
  const color = useColors();
  if (spends.length === 0) {
    return (
      <EmptyState
        body="Every spend shows here for everyone, so it stays fair."
        icon="zap"
        title="Nobody spent points yet"
      />
    );
  }
  return (
    <FlatList
      contentContainerStyle={styles.list}
      data={spends}
      keyExtractor={(spend) => spend.id}
      renderItem={({ item: spend }) => (
        <View
          accessibilityLabel={`${spendLine(spend)}, ${points(spend.price)}, at ${timeOfDay(spend.atMs)}`}
          accessible
          style={styles.row}
        >
          <View style={[styles.circle, { backgroundColor: spend.byMe ? color.tint : color.raised }]}>
            <Icon color={color.warning} name={buyWords(spend.what).icon} size={18} />
          </View>
          <View style={styles.text}>
            <Text numberOfLines={2} variant="item">
              {spendLine(spend)}
            </Text>
            <Text tone="muted" variant="caption">
              {timeOfDay(spend.atMs)}
            </Text>
          </View>
          <Text variant="strong" style={[styles.numbers, { color: color.warning }]}>
            −{spend.price}
          </Text>
        </View>
      )}
      showsVerticalScrollIndicator={false}
      style={styles.fill}
    />
  );
}

const styles = StyleSheet.create({
  fill: { flex: 1 },
  list: { gap: 4, paddingBottom: space.l },
  row: { flexDirection: "row", alignItems: "center", gap: 12, minHeight: 56, paddingVertical: 6 },
  circle: { width: 40, height: 40, borderRadius: 20, alignItems: "center", justifyContent: "center" },
  text: { flex: 1, gap: 2 },
  numbers: { fontVariant: ["tabular-nums"] },
});
