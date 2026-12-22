import { useCallback, useEffect, useRef, useState } from "react";

import { call, commands, describe, events, useEvent, type Appearance, type ProjectInfo, type ZoomBlock } from "../../ipc";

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
  /** Replaces the zooms (in time order): shown and saved like the scene. */
  setZooms: (zooms: ZoomBlock[]) => void;
  /** Makes zooms from the clicks again, keeping the user's own. */
  suggestZooms: () => void;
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
  const pending = useRef<{ appearance?: Appearance; zooms?: ZoomBlock[] }>({});
  const frame = useRef(0);
  const send = useCallback(() => {
    cancelAnimationFrame(frame.current);
    frame.current = 0;
    const { appearance, zooms } = pending.current;
    pending.current = {};
    const failed = (e: unknown) => {
      setError(describe(e));
    };
    if (appearance) call(commands.setAppearance(appearance)).catch(failed);
    if (zooms) call(commands.setZooms(zooms)).catch(failed);
  }, []);
  const schedule = useCallback(
    (change: { appearance: Appearance } | { zooms: ZoomBlock[] }) => {
      setProject((p) => p && { ...p, ...change });
      pending.current = { ...pending.current, ...change };
      if (frame.current === 0) frame.current = requestAnimationFrame(send);
    },
    [send],
  );
  const setAppearance = useCallback(
    (appearance: Appearance) => {
      schedule({ appearance });
    },
    [schedule],
  );
  const setZooms = useCallback(
    (zooms: ZoomBlock[]) => {
      schedule({ zooms });
    },
    [schedule],
  );
  const suggestZooms = useCallback(() => {
    send();
    call(commands.suggestZooms())
      .then((zooms) => {
        setProject((p) => p && { ...p, zooms });
      })
      .catch((e: unknown) => {
        setError(describe(e));
      });
  }, [send]);
  useEffect(() => send, [send]);
  useEvent(events.saveFailed, (f) => {
    setError(`The changes could not be saved: ${f.error.message}`);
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

  return { project, path, opening, error, clearError, open, close, setAppearance, setZooms, suggestZooms };
}
