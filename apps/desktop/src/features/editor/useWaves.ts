import { useEffect, useState } from "react";

import { call, commands, type SoundWaves } from "../../ipc";

/** The shapes of the open project's sounds, once read; `path` is `null` when they are not shown. */
export function useWaves(path: string | null): SoundWaves | null {
  const [state, setState] = useState<{ path: string; waves: SoundWaves } | null>(null);
  useEffect(() => {
    if (path === null) return;
    let cancelled = false;
    call(commands.projectWaves())
      .then((waves) => {
        if (!cancelled) setState({ path, waves });
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, [path]);
  return state?.path === path ? state.waves : null;
}
