import { useSyncExternalStore } from "react";
import { Alert, Platform } from "react-native";

import { act, reason } from "@/lib/party";

export interface Question {
  title: string;
  /** What saying yes does. */
  body?: string;
  /** The words on the button that goes ahead. */
  yes: string;
  /** The words on the button that does not. Without them there is one button. */
  no?: string;
  /** Saying yes stops or removes something. */
  destructive?: boolean;
}

/** A question that waits for its answer in the `Asker` of the root layout. */
export interface Open extends Question {
  answer: (yes: boolean) => void;
}

// Android: React Native's alert is the dialog of before Material 3, so the
// question waits here for the Material dialog that `Asker` draws.
let open: Open | null = null;
const watchers = new Set<() => void>();
const show = (next: Open | null) => {
  open = next;
  for (const watcher of watchers) watcher();
};

/** The question that waits for an answer, for `Asker`. */
export function useQuestion(): Open | null {
  return useSyncExternalStore(
    (watcher) => {
      watchers.add(watcher);
      return () => watchers.delete(watcher);
    },
    () => open,
  );
}

function put(question: Question): Promise<boolean> {
  const words = question.body === undefined ? question.title : `${question.title}\n\n${question.body}`;
  if (Platform.OS === "web") {
    // React Native's alert does nothing in a browser.
    if (question.no === undefined) {
      globalThis.alert(words);
      return Promise.resolve(true);
    }
    return Promise.resolve(globalThis.confirm(words));
  }
  return new Promise((resolve) => {
    if (Platform.OS === "android") {
      // A question that was still open counts as not answered with yes.
      open?.answer(false);
      show({
        ...question,
        answer: (yes) => {
          show(null);
          resolve(yes);
        },
      });
      return;
    }
    const yes = {
      text: question.yes,
      style: question.destructive === true ? ("destructive" as const) : ("default" as const),
      onPress: () => resolve(true),
    };
    Alert.alert(
      question.title,
      question.body,
      question.no === undefined
        ? [yes]
        : [{ text: question.no, style: "cancel", onPress: () => resolve(false) }, yes],
    );
  });
}

/**
 * Asks before something that cannot be taken back, with the platform's own
 * alert. Resolves to whether they went ahead.
 */
export function ask(question: Question & { no?: string }): Promise<boolean> {
  return put({ ...question, no: question.no ?? "Cancel" });
}

/** Says that something did not happen, and why. */
export function tell(title: string, body: string): void {
  void put({ title, body, yes: "OK" });
}

/**
 * Asks, and on yes runs the action on the node. A refusal is told in the
 * node's own words. Resolves to whether it went through.
 */
export async function askThen(question: Question, action: () => Promise<unknown>): Promise<boolean> {
  if (!(await ask(question))) return false;
  try {
    await act(action);
    return true;
  } catch (error) {
    tell("That didn't work", reason(error));
    return false;
  }
}
