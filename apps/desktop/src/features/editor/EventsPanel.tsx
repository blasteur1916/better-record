import type { ProjectInfo } from "../../ipc";
import { formatTime } from "../../lib/time";
import { cn, Icon, Panel } from "../../ui";

type Props = { project: ProjectInfo; timeMs: number; onSeek: (ms: number) => void };

/** The recorded clicks and shortcuts; selecting one moves the playhead there. */
export function EventsPanel({ project, timeMs, onSeek }: Props) {
  // The last event at or before the playhead.
  const current = project.events.reduce((found, e, i) => (e.timeMs <= timeMs ? i : found), -1);
  return (
    <Panel
      title="Events"
      className="h-full"
      action={<span className="text-xs text-fg-subtle tabular">{project.events.length}</span>}
    >
      {project.events.length === 0 ? (
        <p className="text-xs text-fg-subtle">No clicks or shortcuts were recorded.</p>
      ) : (
        <ol className="-mx-2 flex flex-col gap-0.5">
          {project.events.map((e, i) => (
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
