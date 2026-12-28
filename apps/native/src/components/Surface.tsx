import { createContext, type ReactNode, useContext } from "react";

const Surface = createContext<"dark" | "light">("dark");

/** Whether this is inside a light card or sheet, where text turns dark. */
export function useOnLight(): boolean {
  return useContext(Surface) === "light";
}

/** Marks what is inside as lying on the theme's light colour. */
export function OnLight({ children }: { children: ReactNode }) {
  return <Surface.Provider value="light">{children}</Surface.Provider>;
}
