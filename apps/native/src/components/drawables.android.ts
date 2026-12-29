// The Material Symbols a Compose control can show (a button, a list row):
// vector drawables, one file per icon, so only these are in the app. A control
// with another icon shows none.

import add from "@expo/material-symbols/add.xml";
import arrowBack from "@expo/material-symbols/arrow_back.xml";
import arrowDownward from "@expo/material-symbols/arrow_downward.xml";
import arrowForward from "@expo/material-symbols/arrow_forward.xml";
import arrowUpward from "@expo/material-symbols/arrow_upward.xml";
import bedtime from "@expo/material-symbols/bedtime.xml";
import bolt from "@expo/material-symbols/bolt.xml";
import check from "@expo/material-symbols/check.xml";
import contentCopy from "@expo/material-symbols/content_copy.xml";
import trash from "@expo/material-symbols/delete.xml";
import link from "@expo/material-symbols/link.xml";
import logout from "@expo/material-symbols/logout.xml";
import militaryTech from "@expo/material-symbols/military_tech.xml";
import musicNote from "@expo/material-symbols/music_note.xml";
import notifications from "@expo/material-symbols/notifications.xml";
import openInNew from "@expo/material-symbols/open_in_new.xml";
import personAdd from "@expo/material-symbols/person_add.xml";
import personRemove from "@expo/material-symbols/person_remove.xml";
import qrCodeScanner from "@expo/material-symbols/qr_code_scanner.xml";
import refresh from "@expo/material-symbols/refresh.xml";
import search from "@expo/material-symbols/search.xml";
import sensors from "@expo/material-symbols/sensors.xml";
import share from "@expo/material-symbols/share.xml";
import skipNext from "@expo/material-symbols/skip_next.xml";
import speaker from "@expo/material-symbols/speaker.xml";
import edit from "@expo/material-symbols/edit.xml";
import error from "@expo/material-symbols/error.xml";
import person from "@expo/material-symbols/person.xml";
import headphones from "@expo/material-symbols/headphones.xml";

import type { IconName } from "./Icon";

export const drawables: Partial<Record<IconName, number>> = {
  "arrow-down": arrowDownward,
  "arrow-left": arrowBack,
  "arrow-right": arrowForward,
  "arrow-up": arrowUpward,
  award: militaryTech,
  bell: notifications,
  check: check,
  copy: contentCopy,
  "external-link": openInNew,
  link: link,
  "log-out": logout,
  moon: bedtime,
  music: musicNote,
  plus: add,
  "qr-code": qrCodeScanner,
  radio: sensors,
  "refresh-cw": refresh,
  search: search,
  share: share,
  "skip-forward": skipNext,
  speaker: speaker,
  "trash-2": trash,
  "user-plus": personAdd,
  "user-x": personRemove,
  zap: bolt,
  "edit-2": edit,
  "alert-circle": error,
  user: person,
  headphones: headphones,
};
