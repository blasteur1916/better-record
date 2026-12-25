import { getVersion } from "@tauri-apps/api/app";
import { useCallback, useEffect, useMemo, useState } from "react";

import { news } from "./news";
import { newsSince } from "./versions";

const KEY = "newsSeen";

export type News = {
  version: string;
  /** Versions to tell about now; often none. */
  entries: typeof news;
  done: () => void;
  /** Shows the last ones again. */
  again: () => void;
};

/** What changed since the app was last used. Nothing for a new user (`toured` is false). */
export function useNews(toured: boolean): News {
  const [version, setVersion] = useState("");
  const [seen, setSeen] = useState(() => localStorage.getItem(KEY));
  useEffect(() => {
    void getVersion().then(setVersion);
  }, []);
  const done = useCallback(() => {
    localStorage.setItem(KEY, version);
    setSeen(version);
  }, [version]);
  useEffect(() => {
    // Everything is new to them: the tour is enough.
    if (version && !toured) localStorage.setItem(KEY, version);
  }, [version, toured]);
  const entries = useMemo(() => (version && toured ? newsSince(news, seen, version) : []), [version, toured, seen]);
  const again = useCallback(() => {
    setSeen(null);
  }, []);
  return { version, entries, done, again };
}
