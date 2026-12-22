import { useCallback, useEffect, useRef, useState } from "react";

import { call, commands, describe, events, useEvent, type Appearance, type ProjectInfo } from "../../ipc";

export type ProjectState = {
  project: ProjectInfo | null;
  /** The bundle being opened (or open). */
  path: string | null;
  opening: boolean;
  error: string | null;
  clearError: () => void;
  open: (path: string) => void;
  close: () => void;
  /** Changes the scene: drawn at once, saved by the app shortly after. */
  setAppearance: (appearance: Appearance) => void;
};

/** The recording open in the editor. */
export function useProject(): ProjectState {
  const [project, setProject] = useState<ProjectInfo | null>(null);
  const [path, setPath] = useState<string | null>(null);
  const [opening, setOpening] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const open = useCallback((target: string) => {
    setPath(target);
    setProject(null);
    setOpening(true);
    setError(null);
    call(commands.openProject(target))
      .then(setProject)
      .catch((e: unknown) => {
        setError(describe(e));
      })
      .finally(() => {
        setOpening(false);
      });
  }, []);

  // While a slider is dragged, at most one update per animation frame.
  const pending = useRef<Appearance | null>(null);
  const frame = useRef(0);
  const send = useCallback(() => {
    cancelAnimationFrame(frame.current);
    frame.current = 0;
    const appearance = pending.current;
    pending.current = null;
    if (appearance) {
      call(commands.setAppearance(appearance)).catch((e: unknown) => {
        setError(describe(e));
      });
    }
  }, []);
  const setAppearance = useCallback(
    (appearance: Appearance) => {
      setProject((p) => p && { ...p, appearance });
      pending.current = appearance;
      if (frame.current === 0) frame.current = requestAnimationFrame(send);
    },
    [send],
  );
  useEffect(() => send, [send]);
  useEvent(events.saveFailed, (f) => {
    setError(`The scene could not be saved: ${f.error.message}`);
  });

  const close = useCallback(() => {
    send();
    void commands.closeProject();
    setProject(null);
    setPath(null);
    setError(null);
  }, [send]);

  const clearError = useCallback(() => {
    setError(null);
  }, []);

  return { project, path, opening, error, clearError, open, close, setAppearance };
}
