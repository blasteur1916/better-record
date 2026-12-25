import { useEffect, useRef, useState } from "react";

import { t } from "../../i18n";
import { call, commands, describe, type ClipBlock } from "../../ipc";
import { editedDuration } from "../../lib/clips";
import { formatDuration } from "../../lib/time";
import { Button, Callout, SegmentedControl, Toggle } from "../../ui";

/** The shortest pause that is removed, in milliseconds. */
export type SilencePause = "500" | "1000" | "2000";
export type SilenceOptions = { pause: SilencePause; keepActions: boolean };

type Props = {
  clips: readonly ClipBlock[];
  /** The choices it opens with. */
  initial: SilenceOptions;
  /** Nothing was recorded but the picture. */
  silent: boolean;
  onChange: (clips: ClipBlock[]) => void;
};

const pauses = [
  { value: "500", label: "0.5 s" },
  { value: "1000", label: "1 s" },
  { value: "2000", label: "2 s" },
] as const;

type State = { kind: "idle" } | { kind: "searching" } | { kind: "done"; removedMs: number } | { kind: "failed"; message: string };

/** Cuts out the moments when nobody speaks. */
export function SilenceSection({ clips, initial, silent, onChange }: Props) {
  const [options, setOptions] = useState(initial);
  const [state, setState] = useState<State>({ kind: "idle" });
  // What is on the timeline now; nothing once the panel is closed.
  const shown = useRef<readonly ClipBlock[] | null>(null);
  useEffect(() => {
    shown.current = clips;
    return () => {
      shown.current = null;
    };
  }, [clips]);

  const remove = () => {
    setState({ kind: "searching" });
    call(commands.withoutSilences([...clips], Number(options.pause), options.keepActions))
      .then((kept) => {
        // The clips were changed meanwhile: these are out of date.
        if (shown.current !== clips) {
          setState({ kind: "idle" });
          return;
        }
        const removedMs = editedDuration(clips) - editedDuration(kept);
        if (removedMs > 0) onChange(kept);
        setState({ kind: "done", removedMs });
      })
      .catch((e: unknown) => {
        setState({ kind: "failed", message: describe(e) });
      });
  };
  const searching = state.kind === "searching";

  return (
    <section aria-label={t("Silences")} className="mt-7 flex flex-col gap-3">
      <h3 className="text-xs font-medium text-fg">{t("Silences")}</h3>
      <p className="text-xs text-fg-subtle">
        {silent ? t("This recording has no sound.") : t("Cuts the pauses where nobody speaks, from this length on.")}
      </p>
      {!silent && (
        <>
          <SegmentedControl
            label={t("Shortest pause removed")}
            options={pauses}
            value={options.pause}
            disabled={searching}
            onChange={(pause) => {
              setOptions({ ...options, pause });
            }}
          />
          <div className="flex items-center justify-between gap-3">
            <span className="text-xs font-medium text-fg">{t("Keep the clicks and typing")}</span>
            <Toggle
              label={t("Keep the clicks and typing")}
              checked={options.keepActions}
              disabled={searching}
              onChange={(keepActions) => {
                setOptions({ ...options, keepActions });
              }}
            />
          </div>
          <Button icon="cut" busy={searching} onClick={remove}>
            {t("Remove the silences")}
          </Button>
          <p role="status" className="text-xs text-fg-subtle empty:hidden">
            {state.kind === "done" &&
              (state.removedMs > 0
                ? t("{time} removed. Undo to bring it back.", { time: formatDuration(state.removedMs) })
                : t("No silence to remove."))}
          </p>
          {state.kind === "failed" && <Callout tone="danger">{state.message}</Callout>}
        </>
      )}
    </section>
  );
}
