import type { IconName } from "./Icon";

/** Only Android draws its symbols from files. See `drawables.android.ts`. */
export const drawables: Partial<Record<IconName, number>> = {};
