import { useState } from "react";

/**
 * The value, or the last one it had when it is null now. A sheet keeps its
 * words while it slides away.
 */
export function useLast<T>(value: T | null): T | null {
  const [last, setLast] = useState(value);
  if (value !== null && value !== last) {
    setLast(value);
  }
  return value ?? last;
}
