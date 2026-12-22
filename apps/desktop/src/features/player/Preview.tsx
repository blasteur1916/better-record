import { useRef } from "react";

import type { ProjectInfo } from "../../ipc";
import { Button, Spinner } from "../../ui";
import { useNativeViewport } from "./useNativeViewport";

type Props = {
  project: ProjectInfo | null;
  opening: boolean;
  onOpen: () => void;
  onError: (message: string) => void;
};

/**
 * The preview area. With a project, the native GPU preview covers it exactly
 * and the page draws nothing there. Without one, the native window is hidden
 * and the empty state below is shown instead.
 */
export function Preview({ project, opening, onOpen, onError }: Props) {
  const slot = useRef<HTMLDivElement>(null);
  const showing = project !== null && !opening;
  useNativeViewport(slot, showing, onError);

  return (
    <div ref={slot} className="relative min-h-0 flex-1 bg-bg" aria-label="Preview">
      {!showing && (
        <div className="absolute inset-0 flex flex-col items-center justify-center gap-4 text-center">
          {opening ? (
            <span className="flex items-center gap-2 text-sm text-fg-subtle">
              <Spinner /> Opening the recording
            </span>
          ) : (
            <>
              <div className="flex flex-col gap-1">
                <p className="text-base text-fg">No recording open</p>
                <p className="text-xs text-fg-subtle">Record a display or a window, or open an existing recording.</p>
              </div>
              <Button icon="folder" onClick={onOpen}>
                Open recording
              </Button>
            </>
          )}
        </div>
      )}
    </div>
  );
}
