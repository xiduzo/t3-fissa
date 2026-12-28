import { Pressable, StyleSheet, View } from "react-native";

import { useColors } from "@/lib/theme";

import { Icon, type IconName } from "./Icon";
import { Text } from "./Text";

export type Tab = "queue" | "people" | "settings";

const tabs: readonly { key: Tab; label: string; icon: IconName }[] = [
  { key: "queue", label: "Queue", icon: "list" },
  { key: "people", label: "People", icon: "users" },
  { key: "settings", label: "Settings", icon: "sliders" },
];

interface Props {
  active: Tab;
  onSelect: (tab: Tab) => void;
  /** The Add button in the middle. */
  onAdd: () => void;
  /** A count on the people tab: how many are here. */
  people?: number;
}

/**
 * The floating bar at the bottom of a party: Queue, the Add button, People,
 * Settings. The active tab shows its name. Put it in the `footer` of a
 * `Screen`.
 */
export function TabBar({ active, onSelect, onAdd, people }: Props) {
  const color = useColors();
  const tab = ({ key, label, icon }: (typeof tabs)[number]) => {
    const chosen = key === active;
    return (
      <Pressable
        accessibilityLabel={key === "people" && people !== undefined ? `${label}, ${people} here` : label}
        accessibilityRole="tab"
        accessibilityState={{ selected: chosen }}
        key={key}
        onPress={() => onSelect(key)}
        style={[styles.tab, chosen && { backgroundColor: color.raised }]}
      >
        <Icon name={icon} size={20} color={chosen ? color.text : "#FFFFFF80"} />
        {chosen && <Text variant="strong">{label}</Text>}
        {key === "people" && people !== undefined && !chosen && (
          <View style={[styles.count, { backgroundColor: color.accent, borderColor: color.bar }]}>
            <Text style={[styles.countText, { color: color.onAccent }]}>{people > 99 ? "99+" : people}</Text>
          </View>
        )}
      </Pressable>
    );
  };
  return (
    <View accessibilityRole="tablist" style={[styles.bar, { backgroundColor: color.bar }]}>
      {tab(tabs[0]!)}
      <Pressable
        accessibilityLabel="Add songs"
        accessibilityRole="button"
        onPress={onAdd}
        style={({ pressed }) => [styles.tab, styles.add, { backgroundColor: color.accent }, pressed && styles.pressed]}
      >
        <Icon name="plus" size={20} color={color.onAccent} />
        <Text variant="strong" tone="onAccent">
          Add
        </Text>
      </Pressable>
      {tab(tabs[1]!)}
      {tab(tabs[2]!)}
    </View>
  );
}

const styles = StyleSheet.create({
  bar: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    height: 64,
    borderRadius: 32,
    padding: 8,
    marginHorizontal: -8,
    boxShadow: "0 8px 24px rgba(0, 0, 0, 0.5)",
  },
  tab: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "center",
    gap: 6,
    height: 48,
    minWidth: 48,
    borderRadius: 24,
    paddingHorizontal: 14,
  },
  add: { paddingHorizontal: 22 },
  pressed: { opacity: 0.8 },
  count: {
    position: "absolute",
    top: 4,
    right: 2,
    minWidth: 18,
    height: 18,
    borderRadius: 9,
    borderWidth: 2,
    alignItems: "center",
    justifyContent: "center",
    paddingHorizontal: 3,
  },
  countText: { fontFamily: "Inter_700Bold", fontSize: 9, lineHeight: 12 },
});
