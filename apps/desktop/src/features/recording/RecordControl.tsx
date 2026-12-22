import { formatClock } from "../../lib/time";
import { Button, Callout } from "../../ui";
import type { RecorderState } from "./useRecorder";

type Props = {
  recorder: RecorderState;
  canStart: boolean;
  onStart: () => void;
};

/** Record / Stop, with the elapsed time while recording. */
export function RecordControl({ recorder, canStart, onStart }: Props) {
  const { status, elapsedMs, sourceLost, error, clearError, stop } = recorder;
  const active = status === "recording" || status === "stopping";

  return (
    <div className="flex flex-col gap-3 border-t border-line p-4">
      {error && (
        <Callout tone="danger" onDismiss={clearError}>
          {error}
        </Callout>
      )}
      {active && (
        <div className="flex items-center justify-between text-xs" aria-live="polite">
          <span className="flex items-center gap-2 text-fg-muted">
            <span className="size-2 animate-pulse rounded-full bg-record" aria-hidden="true" />
            {status === "stopping" ? "Finishing the recording" : sourceLost ? "Source closed" : "Recording"}
          </span>
          <span className="font-mono text-fg tabular">{formatClock(elapsedMs)}</span>
        </div>
      )}
      {active ? (
        <Button variant="secondary" size="lg" icon="stop" busy={status === "stopping"} onClick={stop}>
          Stop recording
        </Button>
      ) : (
        <Button
          variant="record"
          size="lg"
          icon="record"
          busy={status === "starting"}
          disabled={!canStart}
          onClick={onStart}
        >
          Record
        </Button>
      )}
    </div>
  );
}
