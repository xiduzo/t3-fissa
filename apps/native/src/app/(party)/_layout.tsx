// A party's three places as the platform's own tab bar: the queue, adding
// songs, the settings. The people open from the faces above the queue.

import { NativeTabs } from "expo-router/native-tabs";

import { useColors } from "@/lib/theme";

export default function PartyTabs() {
  const color = useColors();
  const { Trigger } = NativeTabs;
  return (
    <NativeTabs
      backBehavior="initialRoute"
      backgroundColor={color.bar}
      iconColor={{ default: color.faint, selected: color.text }}
      indicatorColor={color.raised}
      labelVisibilityMode="labeled"
      labelStyle={{ default: { color: color.faint }, selected: { color: color.text } }}
      rippleColor={color.raised}
      tintColor={color.accent}
    >
      <Trigger name="party">
        <Trigger.Icon sf="music.note.list" md="queue_music" />
        <Trigger.Label>Queue</Trigger.Label>
      </Trigger>
      <Trigger name="add">
        <Trigger.Icon sf="plus.circle.fill" md="add_circle" />
        <Trigger.Label>Add</Trigger.Label>
      </Trigger>
      <Trigger name="rules">
        <Trigger.Icon sf="slider.horizontal.3" md="tune" />
        <Trigger.Label>Settings</Trigger.Label>
      </Trigger>
    </NativeTabs>
  );
}
