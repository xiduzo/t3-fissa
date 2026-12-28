import { useEffect, useState } from "react";

export type Asked<T> =
  | { status: "idle" }
  | { status: "loading" }
  | { status: "done"; value: T }
  | { status: "failed"; error: unknown };

/**
 * Asks for something and says how far that is. `key` names what to ask for:
 * a new key asks again, null asks for nothing. `ask` must be a stable
 * function. With `waitMs` it waits that long first, and a key that changes in
 * the meantime is never asked for: a search while the member types.
 */
export function useAsked<T>(
  key: string | null,
  ask: (key: string) => Promise<T>,
  waitMs = 0,
): [Asked<T>, () => void] {
  const [answer, setAnswer] = useState<{ key: string; asked: Asked<T> } | null>(null);
  const [again, setAgain] = useState(0);

  useEffect(() => {
    if (key === null) {
      return;
    }
    let current = true;
    const timer = setTimeout(() => {
      ask(key).then(
        (value) => {
          if (current) {
            setAnswer({ key, asked: { status: "done", value } });
          }
        },
        (error: unknown) => {
          if (current) {
            setAnswer({ key, asked: { status: "failed", error } });
          }
        },
      );
    }, waitMs);
    return () => {
      current = false;
      clearTimeout(timer);
    };
  }, [key, ask, waitMs, again]);

  const retry = () => {
    setAnswer(null);
    setAgain((count) => count + 1);
  };

  if (key === null) {
    return [{ status: "idle" }, retry];
  }
  return [answer?.key === key ? answer.asked : { status: "loading" }, retry];
}
