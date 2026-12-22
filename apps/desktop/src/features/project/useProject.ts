import { useCallback, useState } from "react";

import { call, commands, describe, type ProjectInfo } from "../../ipc";

export type ProjectState = {
  project: ProjectInfo | null;
  opening: boolean;
  error: string | null;
  clearError: () => void;
  /** Asks for a bundle, then opens it. */
  pick: () => void;
  open: (path: string) => void;
  close: () => void;
};

export function useProject(): ProjectState {
  const [project, setProject] = useState<ProjectInfo | null>(null);
  const [opening, setOpening] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const open = useCallback((path: string) => {
    setOpening(true);
    setError(null);
    call(commands.openProject(path))
      .then(setProject)
      .catch((e: unknown) => {
        setError(describe(e));
      })
      .finally(() => {
        setOpening(false);
      });
  }, []);

  const pick = useCallback(() => {
    call(commands.pickProject())
      .then((path) => {
        if (path !== null) open(path);
      })
      .catch((e: unknown) => {
        setError(describe(e));
      });
  }, [open]);

  const close = useCallback(() => {
    void commands.closeProject();
    setProject(null);
  }, []);

  const clearError = useCallback(() => {
    setError(null);
  }, []);

  return { project, opening, error, clearError, pick, open, close };
}
