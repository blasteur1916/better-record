import { formatTime } from "../../lib/time";
import { IconButton, Scrubber } from "../../ui";
import type { Player } from "./usePlayer";

type Props = {
  player: Player;
  enabled: boolean;
};

/** Play / pause, position and scrubbing, under the preview. */
export function Transport({ player, enabled }: Props) {
  const { state, toggle, seek, setScrubbing } = player;
  return (
    <div className="flex h-transport shrink-0 items-center gap-3 border-t border-line bg-panel px-4">
      <IconButton
        icon={state.playing ? "pause" : "play"}
        label={state.playing ? "Pause (Space)" : "Play (Space)"}
        size="lg"
        disabled={!enabled}
        onClick={toggle}
      />
      <span className="w-16 text-right font-mono text-xs text-fg tabular">{formatTime(state.timeMs)}</span>
      <Scrubber
        label="Playhead"
        value={state.timeMs}
        max={state.durationMs}
        onSeek={seek}
        onScrubbingChange={setScrubbing}
        disabled={!enabled}
        valueText={`${formatTime(state.timeMs)} of ${formatTime(state.durationMs)}`}
      />
      <span className="w-16 font-mono text-xs text-fg-subtle tabular">{formatTime(state.durationMs)}</span>
    </div>
  );
}
