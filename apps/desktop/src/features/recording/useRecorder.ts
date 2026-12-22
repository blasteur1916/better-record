import { useCallback, useEffect, useState } from "react";

import { call, commands, describe, events, useEvent, type RecordingFinished, type SourceRef } from "../../ipc";

export type RecorderStatus = "idle" | "starting" | "recording" | "stopping";

export type RecorderState = {
  status: RecorderStatus;
  elapsedMs: number;
  /** The source went away: the recording is ending on its own. */
  sourceLost: boolean;
  error: string | null;
  clearError: () => void;
  start: (source: SourceRef) => void;
  stop: () => void;
};

/**
 * Recording state. The end of a recording is always reported by the
 * `recordingFinished` event, whether it was stopped here or ended on its own.
 */
export function useRecorder(onFinished: (finished: RecordingFinished) => void): RecorderState {
  const [status, setStatus] = useState<RecorderStatus>("idle");
  const [elapsedMs, setElapsedMs] = useState(0);
  const [sourceLost, setSourceLost] = useState(false);
  const [error, setError] = useState<string | null>(null);

  // A reload of the page during a recording picks it up again.
  useEffect(() => {
    void commands.isRecording().then((recording) => {
      if (recording) setStatus("recording");
    });
  }, []);

  useEvent(events.recordingProgress, (p) => {
    setElapsedMs(p.elapsedMs);
    setSourceLost(p.sourceLost);
  });

  useEvent(events.recordingFinished, (f) => {
    setStatus("idle");
    setElapsedMs(0);
    setSourceLost(false);
    if (f.error) setError(`The recording ended early: ${f.error.message}`);
    onFinished(f);
  });

  const start = useCallback((source: SourceRef) => {
    setStatus("starting");
    setError(null);
    call(commands.startRecording(source))
      .then(() => {
        setElapsedMs(0);
        setStatus("recording");
      })
      .catch((e: unknown) => {
        setError(describe(e));
        setStatus("idle");
      });
  }, []);

  const stop = useCallback(() => {
    setStatus("stopping");
    call(commands.stopRecording()).catch((e: unknown) => {
      setError(describe(e));
      setStatus("idle");
    });
  }, []);

  const clearError = useCallback(() => {
    setError(null);
  }, []);

  return { status, elapsedMs, sourceLost, error, clearError, start, stop };
}
