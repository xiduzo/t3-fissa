// The party as the screens see it: start the node once, then keep the newest
// view that Rust pushes (ADR-0013).

import { Paths } from "expo-file-system";
import * as SecureStore from "expo-secure-store";
import * as fissa from "fissa-node";
import { useSyncExternalStore } from "react";
import { AppState } from "react-native";

import { meetTheMac } from "./emulator";

const SECRET = "fissa.device-secret";

let starting: Promise<void> | undefined;
let failed = false;
let next: (() => Promise<unknown>) | undefined;

/** What to do each time the node has started: at launch, or at a later try. */
export function afterStart(work: () => Promise<unknown>): void {
  next = work;
}

/** Starts the node as the member this device was on its last launch. */
export function startNode(): Promise<void> {
  starting ??= (async () => {
    const kept = await SecureStore.getItemAsync(SECRET);
    // The node wants a path, not a file:// address.
    const documents = decodeURIComponent(Paths.document.uri.replace(/^file:\/\//, ""));
    const dataDir = `${documents.replace(/\/$/, "")}/fissa`;
    const { secret } = await fissa.start(kept, dataDir);
    // Written at every start: iOS can start the app while the phone is
    // locked, and an item from before that was thought of cannot be read then.
    await SecureStore.setItemAsync(SECRET, secret, {
      keychainAccessible: SecureStore.AFTER_FIRST_UNLOCK,
    });
    failed = false;
    look();
    meetTheMac();
    void next?.().catch(() => undefined);
  })().catch((error: unknown) => {
    starting = undefined;
    failed = true;
    throw error;
  });
  return starting;
}

let current: fissa.View | null = null;
const listeners = new Set<() => void>();
let pushed: { remove(): void } | undefined;

/** Takes in a view, unless a newer one is here already. */
function take(view: fissa.View): void {
  if (current !== null && view.version <= current.version) {
    return;
  }
  current = view;
  for (const listener of listeners) {
    listener();
  }
}

/**
 * Reads the view now, without waiting for it to be pushed: after an action,
 * so that a member sees what they did at once.
 */
export function look(): void {
  try {
    take(fissa.view());
  } catch {
    // The node has not started yet.
  }
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  if (listeners.size === 1) {
    try {
      pushed = fissa.onView(take);
    } catch {
      // A build without a node. `startNode` says so on the home screen.
    }
    look();
  }
  return () => {
    listeners.delete(listener);
    if (listeners.size === 0) {
      pushed?.remove();
      pushed = undefined;
    }
  };
}

// No view is pushed while the app is off the screen.
AppState.addEventListener("change", (state) => {
  if (state !== "active") {
    return;
  }
  if (failed) {
    void startNode().catch(() => undefined);
  } else {
    look();
  }
});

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
