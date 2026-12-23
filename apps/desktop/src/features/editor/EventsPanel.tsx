import type { TimelineEvent } from "../../ipc";
import { formatTime } from "../../lib/time";
import { cn, Icon, Panel, Toggle } from "../../ui";
import { t } from "../../i18n";

type Props = {
  events: readonly TimelineEvent[];
  timeMs: number;
  onSeek: (ms: number) => void;
  showShortcuts: boolean;
  onShowShortcuts: (show: boolean) => void;
};

/** The recorded clicks and shortcuts; selecting one moves the playhead there. */
export function EventsPanel({ events, timeMs, onSeek, showShortcuts, onShowShortcuts }: Props) {
  // The last event at or before the playhead.
  const current = events.reduce((found, e, i) => (e.timeMs <= timeMs ? i : found), -1);
  return (
    <Panel
      title={t("Events")}
      className="h-full"
      action={<span className="text-xs text-fg-subtle tabular">{events.length}</span>}
    >
      <div className="mb-5 flex items-center justify-between gap-4">
        <span className="flex flex-col gap-1">
          <span className="text-xs font-medium text-fg">{t("Show shortcuts in the video")}</span>
          <span className="text-xs text-fg-subtle">{t("Ctrl+C and others appear when you press them.")}</span>
        </span>
        <Toggle label={t("Show shortcuts in the video")} checked={showShortcuts} onChange={onShowShortcuts} />
      </div>
      {events.length === 0 ? (
        <p className="text-xs text-fg-subtle">{t("No clicks or shortcuts were recorded.")}</p>
      ) : (
        <ol className="-mx-2 flex flex-col gap-0.5">
          {events.map((e, i) => (
            <li key={`${e.timeMs}-${i}`}>
              <button
                type="button"
                onClick={() => {
                  onSeek(e.timeMs);
                }}
                aria-current={i === current ? "true" : undefined}
                className={cn(
                  "flex w-full items-center gap-3 rounded-lg px-2.5 py-2 text-left text-xs font-medium transition-colors",
                  i === current ? "bg-accent-soft text-fg" : "text-fg-muted hover:bg-hover hover:text-fg",
                )}
              >
                <span className="flex size-7 shrink-0 items-center justify-center rounded-md bg-raised text-fg">
                  <Icon name={e.kind === "click" ? "click" : "keyboard"} size={18} />
                </span>
                <span className="min-w-0 flex-1 truncate">{e.label}</span>
                <span className="text-2xs text-fg-subtle tabular">{formatTime(e.timeMs)}</span>
              </button>
            </li>
          ))}
        </ol>
      )}
    </Panel>
  );
}
