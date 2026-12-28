// A party's four places as the platform's own tab bar: the queue, adding
// songs, the people in the room, the settings.

import { NativeTabs } from "expo-router/native-tabs";

import { useParty } from "@/lib/party";
import { useColors } from "@/lib/theme";

export default function PartyTabs() {
  const color = useColors();
  const party = useParty();
  const here = party?.members.filter((member) => member.here).length ?? 0;
  const { Trigger } = NativeTabs;
  return (
    <NativeTabs
      backBehavior="initialRoute"
      backgroundColor={color.bar}
      badgeBackgroundColor={color.accent}
      badgeTextColor={color.onAccent}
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
      <Trigger name="people">
        <Trigger.Icon sf="person.2.fill" md="group" />
        <Trigger.Label>People</Trigger.Label>
        <Trigger.Badge hidden={here < 2}>{here > 99 ? "99+" : String(here)}</Trigger.Badge>
      </Trigger>
      <Trigger name="rules">
        <Trigger.Icon sf="slider.horizontal.3" md="tune" />
        <Trigger.Label>Settings</Trigger.Label>
      </Trigger>
    </NativeTabs>
  );
}
