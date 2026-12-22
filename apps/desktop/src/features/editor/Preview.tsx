import { useRef } from "react";

import { Button, Spinner } from "../../ui";
import { useNativeViewport } from "./useNativeViewport";

type Props = {
  /** The native GPU preview covers the area (a project is open). */
  showing: boolean;
  opening: boolean;
  onBack: () => void;
  onError: (message: string) => void;
};

/**
 * The preview area. While `showing`, the native GPU preview covers the slot
 * exactly and the page draws nothing over it (the native window is above
 * the page). Otherwise the native window is hidden and the page shows the
 * opening or failed state in its place.
 */
export function Preview({ showing, opening, onBack, onError }: Props) {
  const slot = useRef<HTMLDivElement>(null);
  useNativeViewport(slot, showing, onError);

  return (
    <div ref={slot} className="relative size-full bg-bg" aria-label="Preview">
      {!showing && !opening && (
        <div className="absolute inset-0 flex flex-col items-center justify-center gap-4 text-sm text-fg-subtle">
          This recording could not be opened.
          <Button onClick={onBack}>Back to recordings</Button>
        </div>
      )}
      {!showing && opening && (
        <div className="absolute inset-0 flex items-center justify-center gap-2 text-sm text-fg-subtle">
          <Spinner /> Opening the recording
        </div>
      )}
    </div>
  );
}
