import { useEffect, useState } from "react";

import { call, commands, describe, type Appearance, type ProjectInfo } from "../../ipc";
import { Button, Callout, Icon, IconButton, Logo, ToolRail } from "../../ui";
import { Titlebar } from "../shell/Titlebar";
import { CanvasBar } from "./CanvasBar";
import { CursorPanel } from "./CursorPanel";
import { DetailsPanel } from "./DetailsPanel";
import { EventsPanel } from "./EventsPanel";
import { Preview } from "./Preview";
import { ScenePanel } from "./ScenePanel";
import { Timeline } from "./Timeline";
import { Transport } from "./Transport";
import type { Player } from "./usePlayer";
import { useSceneAssets } from "./useSceneAssets";

type Tool = "scene" | "cursor" | "events" | "details";

const tools = [
  { value: "scene", label: "Scene", icon: "scene" },
  { value: "cursor", label: "Cursor", icon: "click" },
  { value: "events", label: "Events", icon: "events" },
  { value: "details", label: "Details", icon: "info" },
] as const;

type Props = {
  project: ProjectInfo | null;
  opening: boolean;
  title: string;
  player: Player;
  notices: { error: string | null; onDismiss: () => void }[];
  onAppearance: (appearance: Appearance) => void;
  onBack: () => void;
  onNewRecording: () => void;
  onError: (message: string) => void;
};

/**
 * One recording: tools on the left, the preview in the middle with the
 * transport under it, the timeline along the bottom. Nothing of the page is
 * ever drawn over the preview.
 */
export function EditorView({ project, opening, title, player, notices, onAppearance, onBack, onNewRecording, onError }: Props) {
  const [tool, setTool] = useState<Tool>("scene");
  const [zoom, setZoom] = useState(1);
  const assets = useSceneAssets(onError);
  const ready = project !== null && !opening;
  const reveal = () => {
    if (project) call(commands.revealInFolder(project.path)).catch((e: unknown) => {
      onError(describe(e));
    });
  };

  // Space plays and pauses, outside text fields and controls.
  const { toggle } = player;
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.code !== "Space" || e.repeat || !ready) return;
      const target = e.target as HTMLElement | null;
      if (target?.closest("button, input, textarea, select, [role=slider], [contenteditable=true]")) return;
      e.preventDefault();
      toggle();
    };
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("keydown", onKey);
    };
  }, [ready, toggle]);

  const shown = notices.filter((n) => n.error !== null);

  return (
    <div className="flex h-full min-h-0 flex-col">
      <Titlebar
        actions={
          <div className="flex items-center gap-2">
            <IconButton icon="folder" label="Show in folder" onClick={reveal} disabled={!project} />
            <Button variant="primary" size="sm" icon="record" onClick={onNewRecording}>
              New recording
            </Button>
          </div>
        }
      >
        <Logo size={26} />
        <button
          type="button"
          onClick={onBack}
          className="flex h-8 shrink-0 items-center gap-2 rounded-md px-2 text-sm font-semibold text-fg transition-colors hover:bg-panel"
        >
          <Icon name="home" size={21} />
          Library
        </button>
        <span className="pointer-events-none text-fg-faint" aria-hidden="true">
          /
        </span>
        <span className="pointer-events-none truncate text-sm font-semibold text-fg-muted" aria-current="page">
          {title}
        </span>
      </Titlebar>

      {shown.length > 0 && (
        <div className="flex shrink-0 flex-col gap-2 px-4 pb-2">
          {shown.map((n) => (
            <Callout key={n.error} tone="danger" onDismiss={n.onDismiss}>
              {n.error}
            </Callout>
          ))}
        </div>
      )}

      <div className="grid min-h-0 flex-1 grid-cols-[var(--spacing-rail)_var(--spacing-panel)_1fr]">
        <ToolRail label="Tools" tools={tools} value={tool} onChange={setTool} />
        <div className="min-h-0 pb-3">
          {project &&
            (tool === "scene" ? (
              <ScenePanel appearance={project.appearance} wallpapers={assets?.wallpapers ?? []} onChange={onAppearance} />
            ) : tool === "cursor" ? (
              <CursorPanel appearance={project.appearance} cursors={assets?.cursors ?? []} onChange={onAppearance} />
            ) : tool === "details" ? (
              <DetailsPanel project={project} onReveal={reveal} />
            ) : (
              <EventsPanel project={project} timeMs={player.state.timeMs} onSeek={player.seek} />
            ))}
        </div>
        <div className="flex min-h-0 min-w-0 flex-col">
          <CanvasBar
            aspect={project?.appearance.aspect ?? "landscape"}
            enabled={ready}
            onChange={(aspect) => {
              if (project) onAppearance({ ...project.appearance, aspect });
            }}
          />
          <div className="min-h-0 flex-1 px-8 pt-1">
            <Preview showing={ready} opening={opening} onBack={onBack} onError={onError} />
          </div>
          <Transport player={player} events={project?.events ?? []} enabled={ready} zoom={zoom} onZoom={setZoom} />
        </div>
      </div>

      {project && <Timeline project={project} player={player} enabled={ready} zoom={zoom} />}
    </div>
  );
}
