import { SymbolView, type AndroidSymbol, type SFSymbol } from "expo-symbols";

import { useColors } from "@/lib/theme";

import { useOnLight } from "./Surface";

/**
 * Each icon of the app under one short name, as the platform's own symbol:
 * an SF Symbol on iOS, a Material Symbol on Android and the web.
 */
const symbols = {
  "alert-circle": { ios: "exclamationmark.circle", android: "error" },
  "alert-triangle": { ios: "exclamationmark.triangle", android: "warning" },
  "arrow-down": { ios: "arrow.down", android: "arrow_downward" },
  "arrow-left": { ios: "arrow.left", android: "arrow_back" },
  "arrow-right": { ios: "arrow.right", android: "arrow_forward" },
  "arrow-up": { ios: "arrow.up", android: "arrow_upward" },
  award: { ios: "rosette", android: "military_tech" },
  bell: { ios: "bell", android: "notifications" },
  check: { ios: "checkmark", android: "check" },
  "check-circle": { ios: "checkmark.circle", android: "check_circle" },
  "chevron-down": { ios: "chevron.down", android: "keyboard_arrow_down" },
  "chevron-right": { ios: "chevron.right", android: "chevron_right" },
  circle: { ios: "circle", android: "radio_button_unchecked" },
  clock: { ios: "clock", android: "schedule" },
  "cloud-off": { ios: "icloud.slash", android: "cloud_off" },
  copy: { ios: "doc.on.doc", android: "content_copy" },
  "edit-2": { ios: "pencil", android: "edit" },
  "external-link": { ios: "arrow.up.right.square", android: "open_in_new" },
  "fast-forward": { ios: "forward", android: "fast_forward" },
  flag: { ios: "flag", android: "flag" },
  headphones: { ios: "headphones", android: "headphones" },
  heart: { ios: "heart", android: "favorite" },
  info: { ios: "info.circle", android: "info" },
  link: { ios: "link", android: "link" },
  list: { ios: "music.note.list", android: "queue_music" },
  lock: { ios: "lock", android: "lock" },
  "log-out": { ios: "rectangle.portrait.and.arrow.right", android: "logout" },
  moon: { ios: "moon", android: "bedtime" },
  monitor: { ios: "desktopcomputer", android: "computer" },
  "more-horizontal": { ios: "ellipsis", android: "more_horiz" },
  "more-vertical": { ios: "ellipsis", android: "more_vert" },
  music: { ios: "music.note", android: "music_note" },
  plus: { ios: "plus", android: "add" },
  "plus-circle": { ios: "plus.circle", android: "add_circle" },
  power: { ios: "power", android: "power_settings_new" },
  "qr-code": { ios: "qrcode.viewfinder", android: "qr_code_scanner" },
  radio: { ios: "dot.radiowaves.left.and.right", android: "sensors" },
  "refresh-cw": { ios: "arrow.clockwise", android: "refresh" },
  repeat: { ios: "repeat", android: "repeat" },
  "rotate-ccw": { ios: "arrow.counterclockwise", android: "replay" },
  search: { ios: "magnifyingglass", android: "search" },
  share: { ios: "square.and.arrow.up", android: "share" },
  shuffle: { ios: "shuffle", android: "shuffle" },
  smartphone: { ios: "iphone", android: "smartphone" },
  "skip-forward": { ios: "forward.end", android: "skip_next" },
  sliders: { ios: "slider.horizontal.3", android: "tune" },
  speaker: { ios: "hifispeaker", android: "speaker" },
  star: { ios: "star", android: "star" },
  tablet: { ios: "ipad", android: "tablet" },
  "trash-2": { ios: "trash", android: "delete" },
  tv: { ios: "tv", android: "tv" },
  "trending-up": { ios: "chart.line.uptrend.xyaxis", android: "trending_up" },
  user: { ios: "person", android: "person" },
  "user-plus": { ios: "person.badge.plus", android: "person_add" },
  "user-x": { ios: "person.badge.minus", android: "person_remove" },
  users: { ios: "person.2", android: "group" },
  "volume-x": { ios: "speaker.slash", android: "volume_off" },
  wifi: { ios: "wifi", android: "wifi" },
  "wifi-off": { ios: "wifi.slash", android: "wifi_off" },
  x: { ios: "xmark", android: "close" },
  "x-circle": { ios: "xmark.circle", android: "cancel" },
  zap: { ios: "bolt", android: "bolt" },
} as const satisfies Record<string, { ios: SFSymbol; android: AndroidSymbol }>;

/** The app's name for an icon. Add one to `symbols` to use it. */
export type IconName = keyof typeof symbols;

interface Props {
  name: IconName;
  size?: number;
  /** Defaults to the text colour of the surface it is on. */
  color?: string;
}

export function Icon({ name, size = 20, color }: Props) {
  const theme = useColors();
  const onLight = useOnLight();
  const { ios, android } = symbols[name];
  return (
    <SymbolView
      name={{ ios, android, web: android }}
      size={size}
      tintColor={color ?? (onLight ? theme.onLight : theme.text)}
    />
  );
}

/** The SF Symbol of an icon, for a native iOS control. */
export function symbol(name: IconName): SFSymbol {
  return symbols[name].ios;
}

/** The Material Symbol of an icon, for a native Android control. */
export function material(name: IconName): AndroidSymbol {
  return symbols[name].android;
}
