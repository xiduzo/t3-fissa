import type { ListItemProps } from "@expo/ui";

type Modifiers = NonNullable<ListItemProps["modifiers"]>;

/** Android takes its list colours from the Material theme of the host. */
export const clearList: Modifiers = [];

export const rowFill = (_color: string): Modifiers => [];
