import { useState } from "react";

import type { ExportOptions } from "../../ipc";
import { formatDuration } from "../../lib/time";
import { Button, Callout, Panel, ProgressBar, SegmentedControl } from "../../ui";
import type { Exporting } from "./useExport";

type Props = {
  exporting: Exporting;
  enabled: boolean;
  /** Nothing was recorded but the picture. */
  silent: boolean;
  onReveal: (path: string) => void;
};

const resolutions = [
  { value: "hd", label: "1080p" },
  { value: "uhd", label: "4K" },
] as const;
const rates = [
  { value: "fps30", label: "30 fps" },
  { value: "fps60", label: "60 fps" },
] as const;

/** Turns the recording into an MP4 file. */
export function ExportPanel({ exporting, enabled, silent, onReveal }: Props) {
  const [options, setOptions] = useState<ExportOptions>({ resolution: "hd", frameRate: "fps60" });
  const { state, start, cancel } = exporting;
  const running = state.kind === "running";
  const busy = running || state.kind === "choosing";
  return (
    <Panel title="Export" className="h-full">
      <div className="flex flex-col gap-6">
        <section aria-label="Resolution" className="flex flex-col gap-3">
          <h3 className="text-xs font-medium text-fg">Resolution</h3>
          <SegmentedControl
            label="Resolution"
            options={resolutions}
            value={options.resolution}
            disabled={busy}
            onChange={(resolution) => {
              setOptions({ ...options, resolution });
            }}
          />
        </section>
        <section aria-label="Frame rate" className="flex flex-col gap-3">
          <h3 className="text-xs font-medium text-fg">Frame rate</h3>
          <SegmentedControl
            label="Frame rate"
            options={rates}
            value={options.frameRate}
            disabled={busy}
            onChange={(frameRate) => {
              setOptions({ ...options, frameRate });
            }}
          />
        </section>
        {running ? (
          <div className="flex flex-col gap-3">
            <div className="flex justify-between text-xs font-medium text-fg tabular">
              <span>{state.cancelling ? "Cancelling" : `${state.percent.toString()}%`}</span>
              {!state.cancelling && state.remainingMs !== null && (
                <span className="text-fg-subtle">{formatDuration(state.remainingMs)} left</span>
              )}
            </div>
            <ProgressBar label="Export" value={state.percent} />
            <Button disabled={state.cancelling} onClick={cancel}>
              Cancel
            </Button>
          </div>
        ) : (
          <div className="flex flex-col gap-3">
            <Button
              variant="primary"
              icon="export"
              busy={state.kind === "choosing"}
              disabled={!enabled}
              onClick={() => {
                start(options);
              }}
            >
              Export MP4
            </Button>
            {silent && <p className="text-xs text-fg-subtle">This recording has no sound.</p>}
          </div>
        )}
        {state.kind === "done" && (
          <div className="flex flex-col gap-3">
            <p className="text-xs font-medium break-words text-fg">Saved as {state.path.split(/[\\/]/).pop()}</p>
            <Button
              icon="folder"
              onClick={() => {
                onReveal(state.path);
              }}
            >
              Show in folder
            </Button>
          </div>
        )}
        {state.kind === "failed" && <Callout tone="danger">{state.message}</Callout>}
      </div>
    </Panel>
  );
}
