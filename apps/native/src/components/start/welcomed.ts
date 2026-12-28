// Whether this device has shown the welcome screen. The home screen sends a
// first launch there; after that the app opens on home.

import * as SecureStore from "expo-secure-store";
import { useSyncExternalStore } from "react";

const KEY = "fissa.welcomed";

let welcomed: boolean | null = null;
let reading: Promise<void> | undefined;
const listeners = new Set<() => void>();

function tell(): void {
  for (const listener of listeners) {
    listener();
  }
}

function read(): void {
  reading ??= SecureStore.getItemAsync(KEY)
    .then(
      (kept) => {
        welcomed = welcomed === true || kept !== null;
      },
      () => {
        // Storage cannot be read. Welcoming twice costs two taps; never
        // welcoming hides how to connect Spotify.
        welcomed = welcomed === true;
      },
    )
    .then(tell);
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  read();
  return () => {
    listeners.delete(listener);
  };
}

/** True once the welcome screen was shown on this device. Null while that is being read. */
export function useWelcomed(): boolean | null {
  return useSyncExternalStore(subscribe, () => welcomed);
}

/** Remembers that the welcome screen was shown. */
export function markWelcomed(): void {
  welcomed = true;
  tell();
  void SecureStore.setItemAsync(KEY, "yes").catch(() => undefined);
}
