import { useCallback, useState } from "react";

const ANIMATIONS = "animations";
const COUNTDOWN = "countdown";

export type Settings = {
  animations: boolean;
  setAnimations: (on: boolean) => void;
  /** Count down before a recording starts. */
  countdown: boolean;
  setCountdown: (on: boolean) => void;
};

/** Preferences of this computer, kept by the web view. */
export function useSettings(): Settings {
  const [animations, set] = useState(() => localStorage.getItem(ANIMATIONS) !== "off");
  const setAnimations = useCallback((on: boolean) => {
    localStorage.setItem(ANIMATIONS, on ? "on" : "off");
    set(on);
  }, []);
  const [countdown, setCount] = useState(() => localStorage.getItem(COUNTDOWN) !== "off");
  const setCountdown = useCallback((on: boolean) => {
    localStorage.setItem(COUNTDOWN, on ? "on" : "off");
    setCount(on);
  }, []);
  return { animations, setAnimations, countdown, setCountdown };
}
