import { motion } from "motion/react";

import type { TimelineEvent } from "../../ipc";
import { formatTime } from "../../lib/time";
import { nextEvent, previousEvent } from "../../lib/timeline";
import { Icon, IconButton, SliderTrack, spring } from "../../ui";
import type { Player } from "./usePlayer";

type Props = {
  player: Player;
  events: readonly TimelineEvent[];
  enabled: boolean;
  /** Timeline magnification, 1 to `MAX_ZOOM`. */
  zoom: number;
  onZoom: (zoom: number) => void;
};

export const MAX_ZOOM = 10;

/** Between the preview and the timeline: position, playback, timeline zoom. */
export function Transport({ player, events, enabled, zoom, onZoom }: Props) {
  const { state, toggle, seek } = player;
  const previous = previousEvent(events, state.timeMs);
  const next = nextEvent(events, state.timeMs);
  const label = state.playing ? "Pause (Space)" : "Play (Space)";
  return (
    <div className="grid h-transport shrink-0 grid-cols-[1fr_auto_1fr] items-center gap-4 px-8">
      <span className="text-right text-xs font-medium text-fg tabular">{formatTime(state.timeMs)}</span>
      <div className="flex items-center gap-2">
        <IconButton icon="previous" label="Previous event" size="lg" disabled={!enabled} className="rounded-full text-fg" onClick={() => { seek(previous ?? 0); }} />
        <motion.button
          type="button"
          aria-label={label}
          title={label}
          disabled={!enabled}
          onClick={toggle}
          whileHover={{ scale: 1.06 }}
          whileTap={{ scale: 0.92 }}
          transition={spring}
          className="flex size-11 items-center justify-center rounded-full bg-fg text-bg disabled:bg-active disabled:text-fg-faint"
        >
          <Icon name={state.playing ? "pause" : "play"} size={24} />
        </motion.button>
        <IconButton icon="next" label="Next event" size="lg" disabled={!enabled} className="rounded-full text-fg" onClick={() => { seek(next ?? state.durationMs); }} />
      </div>
      <div className="flex items-center justify-between gap-4">
        <span className="text-xs font-medium text-fg-subtle tabular">{formatTime(state.durationMs)}</span>
        <div className="flex items-center gap-2.5 text-fg-subtle">
          <Icon name="zoomOut" size={18} />
          <div className="flex w-24 items-center">
            <SliderTrack thin label="Timeline zoom" value={zoom} min={1} max={MAX_ZOOM} step={0.25} valueText={`${zoom.toString()}x`} onChange={onZoom} />
          </div>
        </div>
      </div>
    </div>
  );
}
