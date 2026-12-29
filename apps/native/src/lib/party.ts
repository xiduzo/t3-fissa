// The party as the screens see it: start the node once, then poll its
// version and fetch a new view when the number has moved.

import { Paths } from "expo-file-system";
import * as SecureStore from "expo-secure-store";
import * as fissa from "fissa-node";
import { useSyncExternalStore } from "react";

import { meetTheMac } from "./emulator";

const SECRET = "fissa.device-secret";
const POLL_MS = 300;

let starting: Promise<void> | undefined;

/** Starts the node as the member this device was on its last launch. */
export function startNode(): Promise<void> {
  starting ??= (async () => {
    const kept = await SecureStore.getItemAsync(SECRET);
    // The node wants a path, not a file:// address.
    const documents = decodeURIComponent(Paths.document.uri.replace(/^file:\/\//, ""));
    const dataDir = `${documents.replace(/\/$/, "")}/fissa`;
    const { secret } = await fissa.start(kept, dataDir);
    if (secret !== kept) {
      await SecureStore.setItemAsync(SECRET, secret);
    }
    look();
    meetTheMac();
  })().catch((error: unknown) => {
    starting = undefined;
    throw error;
  });
  return starting;
}

let current: fissa.View | null = null;
const listeners = new Set<() => void>();
let timer: ReturnType<typeof setInterval> | undefined;

/** Fetches a new view if there is one. Call it after an action. */
export function look(): void {
  try {
    if (current !== null && fissa.version() === current.version) {
      return;
    }
    current = fissa.view();
  } catch {
    // The node has not started yet.
    return;
  }
  for (const listener of listeners) {
    listener();
  }
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  if (listeners.size === 1) {
    look();
    timer = setInterval(look, POLL_MS);
  }
  return () => {
    listeners.delete(listener);
    if (listeners.size === 0) {
      clearInterval(timer);
    }
  };
}

/** The current view, or null until the node has started. */
export function useParty(): fissa.View | null {
  return useSyncExternalStore(subscribe, () => current);
}

/** Runs an action on the node and shows its result at once. */
export async function act<T>(action: () => Promise<T>): Promise<T> {
  try {
    return await action();
  } finally {
    look();
  }
}

/** What to tell the user when an action failed. */
export function reason(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}
