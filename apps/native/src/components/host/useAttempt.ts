import { useState } from "react";

import { act, reason } from "@/lib/party";

/**
 * Runs actions on the node for one screen or sheet: `busy` while one runs,
 * `problem` with the node's words when it was refused.
 */
export function useAttempt() {
  const [problem, setProblem] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  /** Resolves to whether the action went through. */
  const attempt = async (action: () => Promise<unknown>): Promise<boolean> => {
    setProblem(null);
    setBusy(true);
    try {
      await act(action);
      setBusy(false);
      return true;
    } catch (error) {
      setProblem(reason(error));
      setBusy(false);
      return false;
    }
  };

  return { problem, busy, attempt, forget: () => setProblem(null) };
}
