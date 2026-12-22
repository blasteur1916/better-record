import { useCallback, useEffect, useState } from "react";

import { Preview } from "./features/player/Preview";
import { Transport } from "./features/player/Transport";
import { usePlayer } from "./features/player/usePlayer";
import { useProject } from "./features/project/useProject";
import { RecordControl } from "./features/recording/RecordControl";
import { useRecorder } from "./features/recording/useRecorder";
import { SourcePicker } from "./features/sources/SourcePicker";
import { useSources } from "./features/sources/useSources";
import type { RecordingFinished, SourceRef } from "./ipc";
import { Button, Callout, IconButton } from "./ui";

export function App() {
  const sources = useSources();
  const project = useProject();
  const player = usePlayer();
  const [kind, setKind] = useState<SourceRef["kind"]>("display");
  const [source, setSource] = useState<SourceRef | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const { open } = project;
  const onFinished = useCallback(
    (f: RecordingFinished) => {
      // What reached the disk is kept even when the recording failed.
      if (f.durationMs > 0 || f.error === null) open(f.bundle);
      if (f.droppedFrames > 0) setNotice(`${f.droppedFrames} frames were dropped during the recording.`);
    },
    [open],
  );
  const recorder = useRecorder(onFinished);
  const busy = recorder.status !== "idle";

  const { toggle } = player;
  const playable = project.project !== null && !project.opening;
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.code !== "Space" || e.repeat || !playable) return;
      const target = e.target as HTMLElement | null;
      if (target?.closest("button, input, textarea, select, [role=slider], [contenteditable=true]")) return;
      e.preventDefault();
      toggle();
    };
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("keydown", onKey);
    };
  }, [playable, toggle]);

  const startRecording = () => {
    if (source) recorder.start(source);
  };

  return (
    <div className="grid h-full grid-cols-[var(--spacing-sidebar)_1fr] grid-rows-[var(--spacing-topbar)_1fr]">
      <header className="col-span-2 flex items-center justify-between border-b border-line bg-panel px-4">
        <div className="flex min-w-0 items-center gap-2 text-sm">
          <span className="font-semibold tracking-tight text-fg">Better Record</span>
          {project.project && (
            <>
              <span className="text-fg-faint" aria-hidden="true">
                /
              </span>
              <span className="truncate text-fg-muted" title={project.project.path}>
                {project.project.title}
              </span>
              <IconButton icon="close" label="Close recording" size="sm" onClick={project.close} />
            </>
          )}
        </div>
        <Button icon="folder" size="sm" variant="ghost" onClick={project.pick} disabled={project.opening}>
          Open
        </Button>
      </header>

      <aside className="flex min-h-0 flex-col border-r border-line bg-panel" aria-label="Recording">
        <SourcePicker
          sources={sources.sources}
          loading={sources.loading}
          error={sources.error}
          onRefresh={sources.refresh}
          kind={kind}
          onKindChange={setKind}
          selected={source}
          onSelect={setSource}
          disabled={busy}
        />
        <RecordControl recorder={recorder} canStart={source !== null && !busy} onStart={startRecording} />
      </aside>

      <main className="flex min-h-0 min-w-0 flex-col">
        {(project.error ?? player.fault ?? notice) !== null && (
          <div className="flex flex-col gap-2 border-b border-line bg-panel px-4 py-2">
            {project.error && (
              <Callout tone="danger" onDismiss={project.clearError}>
                {project.error}
              </Callout>
            )}
            {player.fault && <Callout tone="warning">{player.fault}</Callout>}
            {notice && (
              <Callout
                tone="neutral"
                onDismiss={() => {
                  setNotice(null);
                }}
              >
                {notice}
              </Callout>
            )}
          </div>
        )}
        <Preview project={project.project} opening={project.opening} onOpen={project.pick} onError={setNotice} />
        <Transport player={player} enabled={playable} />
      </main>
    </div>
  );
}
