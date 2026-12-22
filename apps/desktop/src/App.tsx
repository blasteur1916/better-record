import { AnimatePresence, motion, MotionConfig } from "motion/react";
import { useCallback, useState, type ReactNode } from "react";

import { EditorView } from "./features/editor/EditorView";
import { useExport } from "./features/editor/useExport";
import { usePlayer } from "./features/editor/usePlayer";
import { useProject } from "./features/editor/useProject";
import { LibraryView } from "./features/library/LibraryView";
import { useLibrary } from "./features/library/useLibrary";
import { NewRecordingView } from "./features/recording/NewRecordingView";
import { useRecorder } from "./features/recording/useRecorder";
import { SettingsView } from "./features/settings/SettingsView";
import { useSettings } from "./features/settings/useSettings";
import { Titlebar } from "./features/shell/Titlebar";
import { TopNav, type Page } from "./features/shell/TopNav";
import { useSources } from "./features/sources/useSources";
import { call, commands, describe, type RecordingFinished } from "./ipc";
import { appear, Callout, Logo } from "./ui";

type View = Page | "editor";

/** A folder name without its `.brec` extension. */
function titleOf(path: string | null): string {
  if (!path) return "";
  const name = path.split(/[\\/]/).filter(Boolean).pop() ?? path;
  return name.replace(/\.brec$/i, "");
}

export function App() {
  const [view, setView] = useState<View>("library");
  const settings = useSettings();
  const [notice, setNotice] = useState<string | null>(null);
  const library = useLibrary();
  const sources = useSources();
  const project = useProject();
  const player = usePlayer();

  const { open } = project;
  const openPath = useCallback(
    (path: string) => {
      setNotice(null);
      open(path);
      setView("editor");
    },
    [open],
  );

  const { refresh } = library;
  const onFinished = useCallback(
    (f: RecordingFinished) => {
      refresh();
      // What reached the disk is kept even when the recording failed.
      if (f.durationMs > 0 || f.error === null) openPath(f.bundle);
      if (f.droppedFrames > 0) setNotice(`${f.droppedFrames} frames were dropped during the recording.`);
    },
    [refresh, openPath],
  );
  const recorder = useRecorder(onFinished, settings.countdown);
  const exporting = useExport((f) => {
    // In the editor, the export panel says it.
    if (view === "editor") return;
    if (f.error) setNotice(`The export failed: ${f.error.message}`);
    else if (!f.cancelled) setNotice(`Exported to ${f.path}`);
  });

  const pickOther = () => {
    call(commands.pickProject())
      .then((path) => {
        if (path !== null) openPath(path);
      })
      .catch((e: unknown) => {
        setNotice(describe(e));
      });
  };
  const back = () => {
    project.close();
    refresh();
    setView("library");
  };
  const folder = library.library?.folder ?? null;
  const revealFolder = folder
    ? () => {
        call(commands.revealInFolder(folder)).catch((e: unknown) => {
          setNotice(describe(e));
        });
      }
    : null;

  if (view === "editor") {
    return (
      <MotionConfig reducedMotion={settings.animations ? "user" : "always"}>
        <EditorView
          project={project.project}
          opening={project.opening}
          title={project.project?.title ?? titleOf(project.path)}
          player={player}
          exporting={exporting}
          notices={[
            { error: project.error, onDismiss: project.clearError },
            { error: player.fault, onDismiss: () => undefined },
            {
              error: notice,
              onDismiss: () => {
                setNotice(null);
              },
            },
          ]}
          onAppearance={project.setAppearance}
          onZooms={project.setZooms}
          onSuggestZooms={project.suggestZooms}
          onClips={project.setClips}
          onSound={project.setSound}
          onBlurs={project.setBlurs}
          onWebcam={project.setWebcam}
          onUndo={project.undo}
          onRedo={project.redo}
          onBack={back}
          onNewRecording={() => {
            back();
            setView("record");
          }}
          onError={setNotice}
        />
      </MotionConfig>
    );
  }

  const pages: Record<Page, ReactNode> = {
    library: (
      <LibraryView
        library={library}
        onOpen={openPath}
        onOpenOther={pickOther}
        onNewRecording={() => {
          setView("record");
        }}
        onError={setNotice}
      />
    ),
    record: <NewRecordingView sources={sources} recorder={recorder} />,
    settings: <SettingsView settings={settings} folder={folder} onRevealFolder={revealFolder} />,
  };

  return (
    <MotionConfig reducedMotion={settings.animations ? "user" : "always"}>
      <div className="relative flex h-full flex-col">
        <Titlebar center={<TopNav page={view} onNavigate={setView} recorder={recorder} />}>
          <Logo size={30} />
        </Titlebar>
        {notice && (
          <div className="relative z-10 shrink-0 px-10 pb-2">
            <Callout
              tone="neutral"
              onDismiss={() => {
                setNotice(null);
              }}
            >
              {notice}
            </Callout>
          </div>
        )}
        <AnimatePresence mode="wait" initial={false}>
          <motion.main
            key={view}
            initial={{ opacity: 0, y: 10, scale: 0.995 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            exit={{ opacity: 0, y: -6, transition: { duration: 0.14 } }}
            transition={appear}
            className="relative min-h-0 flex-1"
          >
            {pages[view]}
          </motion.main>
        </AnimatePresence>
      </div>
    </MotionConfig>
  );
}
