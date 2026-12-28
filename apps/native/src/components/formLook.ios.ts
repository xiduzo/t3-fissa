import { listRowBackground, scrollContentBackground } from "@expo/ui/swift-ui/modifiers";

/** Takes the system's grey from behind a native list, so the party's colour shows. */
export const clearList = [scrollContentBackground("hidden")];

/** The fill of a row of a native list. */
export const rowFill = (color: string) => [listRowBackground(color)];
