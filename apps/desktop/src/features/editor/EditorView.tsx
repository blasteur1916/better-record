import { useEffect, useRef, useState } from "react";

import { call, commands, describe, type Appearance, type ProjectInfo, type ZoomBlock } from "../../ipc";
import { Button, Callout, Icon, IconButton, Logo, ToolRail } from "../../ui";
import { addZoom, ARRIVAL_MS } from "../../lib/zooms";
import { Titlebar } from "../shell/Titlebar";
import { CanvasBar } from "./CanvasBar";
import { CursorPanel } from "./CursorPanel";
import { DetailsPanel } from "./DetailsPanel";
import { ExportPanel } from "./ExportPanel";
import { EventsPanel } from "./EventsPanel";
import { Preview } from "./Preview";
import { ScenePanel } from "./ScenePanel";
import { Timeline } from "./Timeline";
import { Transport } from "./Transport";
import type { Player } from "./usePlayer";
import type { Exporting } from "./useExport";
import { useFilmstrip } from "./useFilmstrip";
import { useSceneAssets } from "./useSceneAssets";
import { ZoomPanel } from "./ZoomPanel";

type Tool = "scene" | "zoom" | "cursor" | "events" | "details" | "export";

const tools = [
  { value: "scene", label: "Scene", icon: "scene" },
  { value: "zoom", label: "Zoom", icon: "zoomIn" },
  { value: "cursor", label: "Cursor", icon: "click" },
  { value: "events", label: "Events", icon: "events" },
  { value: "details", label: "Details", icon: "info" },
  { value: "export", label: "Export", icon: "export" },
] as const;

type Props = {
  project: ProjectInfo | null;
  opening: boolean;
  title: string;
  player: Player;
  exporting: Exporting;
  notices: { error: string | null; onDismiss: () => void }[];
  onAppearance: (appearance: Appearance) => void;
  onZooms: (zooms: ZoomBlock[]) => void;
  onSuggestZooms: () => void;
  onBack: () => void;
  onNewRecording: () => void;
  onError: (message: string) => void;
};

/**
 * One recording: tools on the left, the preview in the middle with the
 * transport under it, the timeline along the bottom. Nothing of the page is
 * ever drawn over the preview.
 */
export function EditorView({
  project,
  opening,
  title,
  player,
  exporting,
  notices,
  onAppearance,
  onZooms,
  onSuggestZooms,
  onBack,
  onNewRecording,
  onError,
}: Props) {
  const [tool, setTool] = useState<Tool>("scene");
  const [zoom, setZoom] = useState(1);
  const [selected, setSelected] = useState<string | null>(null);
  const assets = useSceneAssets(onError);
  const strip = useFilmstrip(project?.path ?? null);
  const ready = project !== null && !opening;
  const revealPath = (path: string) => {
    call(commands.revealInFolder(path)).catch((e: unknown) => {
      onError(describe(e));
    });
  };
  const reveal = () => {
    if (project) revealPath(project.path);
  };

  const { toggle, seek } = player;
  const { timeMs, playing } = player.state;
  // Selecting a zoom opens its settings, and shows it.
  const select = (id: string | null) => {
    setSelected(id);
    const zoom = project?.zooms.find((z) => z.id === id);
    if (!zoom) return;
    setTool("zoom");
    if (!playing && (timeMs < zoom.startMs || timeMs >= zoom.endMs)) seek(Math.min(zoom.startMs + ARRIVAL_MS, zoom.endMs - 1));
  };
  const removeZoom = (id: string) => {
    setSelected(null);
    if (project) onZooms(project.zooms.filter((z) => z.id !== id));
  };
  const added = project && ready ? addZoom(project.zooms, "", timeMs, project.durationMs) : null;
  const add =
    added &&
    (() => {
      const id = crypto.randomUUID();
      onZooms(added.map((z) => (z.id === "" ? { ...z, id } : z)));
      setSelected(id);
    });

  // Delete removes the selected zoom, outside text fields.
  const remove = useRef(removeZoom);
  useEffect(() => {
    remove.current = removeZoom;
  });
  useEffect(() => {
    if (selected === null) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Delete" && e.key !== "Backspace") return;
      const target = e.target as HTMLElement | null;
      if (target?.closest("input:not([type=range]), textarea, [contenteditable=true]")) return;
      e.preventDefault();
      remove.current(selected);
    };
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("keydown", onKey);
    };
  }, [selected]);

  // Space plays and pauses, outside text fields and controls.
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
            <Button size="sm" icon="record" onClick={onNewRecording}>
              New recording
            </Button>
            <Button variant="primary" size="sm" icon="export" disabled={!project} onClick={() => { setTool("export"); }}>
              {exporting.state.kind === "running" ? `Exporting ${exporting.state.percent.toString()}%` : "Export"}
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
            ) : tool === "zoom" ? (
              <ZoomPanel
                onAppearance={onAppearance}
                project={project}
                strip={strip}
                selected={selected}
                onSelect={select}
                onChange={onZooms}
                onAdd={add}
                onRemove={removeZoom}
                onSuggest={onSuggestZooms}
              />
            ) : tool === "cursor" ? (
              <CursorPanel appearance={project.appearance} cursors={assets?.cursors ?? []} onChange={onAppearance} />
            ) : tool === "details" ? (
              <DetailsPanel project={project} onReveal={reveal} />
            ) : tool === "export" ? (
              <ExportPanel exporting={exporting} enabled={ready} onReveal={revealPath} />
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

      {project && (
        <Timeline
          project={project}
          strip={strip}
          player={player}
          enabled={ready}
          zoom={zoom}
          selected={selected}
          onSelect={select}
          onZooms={onZooms}
        />
      )}
    </div>
  );
}
