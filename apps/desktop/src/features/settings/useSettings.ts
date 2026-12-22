import { useCallback, useState } from "react";

const ANIMATIONS = "animations";

export type Settings = { animations: boolean; setAnimations: (on: boolean) => void };

/** Preferences of this computer, kept by the web view. */
export function useSettings(): Settings {
  const [animations, set] = useState(() => localStorage.getItem(ANIMATIONS) !== "off");
  const setAnimations = useCallback((on: boolean) => {
    localStorage.setItem(ANIMATIONS, on ? "on" : "off");
    set(on);
  }, []);
  return { animations, setAnimations };
}
