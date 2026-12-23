import { useEffect, useState } from "react";

import type { SourceRef, Sources } from "../../ipc";
import { formatClock } from "../../lib/time";
import { Button, Callout, cn, Icon, IconButton, Menu, SegmentedControl, Spinner, Toggle, type IconName } from "../../ui";
import type { SourcesState } from "../sources/useSources";
import type { RecorderState } from "./useRecorder";
import { useSound, type SoundChoice } from "./useSound";
import { useWebcam, type WebcamChoice } from "./useWebcam";
import { t } from "../../i18n";

type Kind = SourceRef["kind"];

const kinds = [
  { value: "display", label: t("Display"), icon: "display" },
  { value: "window", label: t("Window"), icon: "window" },
] as const;

type Card = { id: string; icon: IconName; title: string; detail: string };

function cards(sources: Sources, kind: Kind): Card[] {
  if (kind === "display") {
    return sources.displays.map((d) => ({
      id: d.id,
      icon: "display",
      title: d.name || t("Display"),
      detail: [
        `${d.width} × ${d.height}`,
        `${d.scalePercent}%`,
        d.refreshHz ? `${d.refreshHz} Hz` : null,
        d.primary ? t("Primary") : null,
      ]
        .filter(Boolean)
        .join(" · "),
    }));
  }
  return sources.windows.map((w) => ({
    id: w.id,
    icon: "window",
    title: w.title,
    detail: `${w.app ?? t("Unknown app")} · ${w.width} × ${w.height}`,
  }));
}

type Props = { sources: SourcesState; recorder: RecorderState };

/** Choose a display or a window, record it, stop. */
export function NewRecordingView({ sources, recorder }: Props) {
  const [kind, setKind] = useState<Kind>("display");
  const [selected, setSelected] = useState<SourceRef | null>(null);
  const sound = useSound();
  const webcam = useWebcam();
  const list = sources.sources ? cards(sources.sources, kind) : [];
  const busy = recorder.status !== "idle";

  // A valid selection: the primary display by default, nothing once the
  // selected window is gone.
  const primary = sources.sources?.displays.find((d) => d.primary) ?? sources.sources?.displays[0];
  const stillThere = selected?.kind === kind && list.some((c) => c.id === selected.id);
  const effective: SourceRef | null = stillThere
    ? selected
    : kind === "display" && primary
      ? { kind: "display", id: primary.id }
      : null;

  // The windows open now, whenever the view opens or a recording ends.
  const { refresh } = sources;
  const { refresh: refreshSound } = sound;
  const { refresh: refreshWebcam } = webcam;
  const idle = recorder.status === "idle";
  useEffect(() => {
    if (!idle) return;
    refresh();
    refreshSound();
    refreshWebcam();
  }, [idle, refresh, refreshSound, refreshWebcam]);

  if (recorder.status === "recording" || recorder.status === "stopping") {
    return <Recording recorder={recorder} />;
  }

  return (
    <div className="flex h-full min-h-0 flex-col">
      <header className="flex shrink-0 flex-col gap-1 px-9 pt-8 pb-6">
        <h1 className="text-title font-semibold text-fg">{t("New recording")}</h1>
        <p className="text-sm text-fg-subtle">{t("Choose a display or a window. The cursor is recorded separately, so it stays sharp at any zoom.")}</p>
      </header>

      <div className="flex shrink-0 items-center gap-2 px-9 pb-5">
        <div className="w-64">
          <SegmentedControl label={t("Source type")} options={kinds} value={kind} onChange={setKind} disabled={busy} />
        </div>
        <IconButton icon="refresh" label={t("Refresh sources")} onClick={() => { refresh(); refreshSound(); refreshWebcam(); }} disabled={sources.loading || busy} />
      </div>

      <div className="min-h-0 flex-1 overflow-y-auto px-9 pt-1 pb-6">
        {sources.error && <Callout tone="danger">{sources.error}</Callout>}
        {sources.loading && !sources.sources ? (
          <div className="flex items-center gap-2 py-6 text-sm text-fg-subtle">
            <Spinner /> {t("Looking for sources")}
          </div>
        ) : list.length === 0 ? (
          <p className="py-6 text-sm text-fg-subtle">
            {kind === "window" ? t("No window to record. Open one, then refresh.") : t("No display found.")}
          </p>
        ) : (
          <div role="listbox" aria-label={kind === "display" ? t("Displays") : t("Windows")} className="grid grid-cols-[repeat(auto-fill,minmax(230px,1fr))] gap-5">
            {list.map((c) => {
              const isSelected = effective?.kind === kind && effective.id === c.id;
              return (
                <button
                  key={c.id}
                  type="button"
                  role="option"
                  aria-selected={isSelected}
                  disabled={busy}
                  onClick={() => {
                    setSelected({ kind, id: c.id });
                  }}
                  className={cn(
                    "flex flex-col overflow-hidden rounded-lg bg-raised text-left transition-shadow disabled:cursor-not-allowed",
                    isSelected ? "ring-2 ring-accent-hover" : "hover:ring-2 hover:ring-line-strong",
                  )}
                >
                  <span
                    className={cn(
                      "flex h-28 w-full items-center justify-center bg-linear-to-br transition-colors",
                      isSelected ? "from-brand-from to-brand-to text-fg" : "from-active to-hover text-fg-muted",
                    )}
                  >
                    <Icon name={c.icon} size={44} />
                  </span>
                  <span className="flex w-full min-w-0 flex-col gap-0.5 px-4 py-3">
                    <span className="truncate text-sm font-semibold text-fg">{c.title}</span>
                    <span className="truncate text-2xs text-fg-subtle tabular">{c.detail}</span>
                  </span>
                </button>
              );
            })}
          </div>
        )}
      </div>

      <Extras sound={sound} webcam={webcam} disabled={busy} />

      <footer className="flex shrink-0 items-center justify-between gap-4 bg-raised/50 px-9 py-4">
        <div className="min-w-0 text-sm text-fg-subtle">
          {recorder.error ? (
            <Callout tone="danger" onDismiss={recorder.clearError}>
              {recorder.error}
            </Callout>
          ) : recorder.status === "counting" ? (
            t("Starting in a moment.")
          ) : effective ? (
            <span className="truncate">
              {t("Records {source}", { source: list.find((c) => c.id === effective.id)?.title ?? "" })}
            </span>
          ) : (
            t("Select what to record.")
          )}
        </div>
        {recorder.status === "counting" ? (
          <Button size="lg" icon="close" className="min-w-36" onClick={recorder.cancel}>
            {t("Cancel")}
          </Button>
        ) : (
        <Button
          variant="record"
          size="lg"
          icon="record"
          className="min-w-36"
          busy={recorder.status === "starting"}
          disabled={effective === null || busy}
          onClick={() => {
            if (effective) recorder.start(effective, sound.sources, webcam.webcam?.id ?? null);
          }}
        >
          {t("Record")}
        </Button>
        )}
      </footer>
    </div>
  );
}

/** The sounds and the webcam that go with the picture. */
function Extras({ sound, webcam: { webcams, webcam, setWebcam }, disabled }: { sound: SoundChoice; webcam: WebcamChoice; disabled: boolean }) {
  const { system, setSystem, microphones, microphone, setMicrophone } = sound;
  return (
    <section aria-label={t("Sound and webcam")} className={cn("grid shrink-0 grid-cols-3 gap-5 px-9 pb-5", disabled && "pointer-events-none opacity-60")}>
      <div className="flex items-center gap-4 rounded-lg bg-raised px-4 py-3">
        <Icon name="sound" size={26} className={system ? "text-fg" : "text-fg-faint"} />
        <span className="flex min-w-0 flex-1 flex-col">
          <span className="text-sm font-semibold text-fg">{t("Computer sound")}</span>
          <span className="truncate text-2xs text-fg-subtle">{t("Everything you hear")}</span>
        </span>
        <Toggle label={t("Computer sound")} checked={system} onChange={setSystem} />
      </div>
      <Menu
        label={t("Microphone")}
        items={[
          { label: t("No microphone"), icon: "close", onSelect: () => { setMicrophone(null); } },
          ...microphones.map((m) => ({ label: m.name, icon: "microphone" as const, onSelect: () => { setMicrophone(m.id); } })),
        ]}
        className="flex items-center gap-4 rounded-lg bg-raised px-4 py-3 text-left transition-colors hover:bg-hover"
      >
        <Icon name="microphone" size={26} className={microphone ? "text-fg" : "text-fg-faint"} />
        <span className="flex min-w-0 flex-1 flex-col">
          <span className="text-sm font-semibold text-fg">{t("Microphone")}</span>
          <span className="truncate text-2xs text-fg-subtle">{microphone?.name ?? (microphones.length === 0 ? t("None found") : t("Off"))}</span>
        </span>
        <Icon name="chevronDown" size={16} className="shrink-0 text-fg-muted" />
      </Menu>
      <Menu
        label={t("Webcam")}
        items={[
          { label: t("No webcam"), icon: "close", onSelect: () => { setWebcam(null); } },
          ...webcams.map((w) => ({ label: w.name, icon: "webcam" as const, onSelect: () => { setWebcam(w.id); } })),
        ]}
        className="flex items-center gap-4 rounded-lg bg-raised px-4 py-3 text-left transition-colors hover:bg-hover"
      >
        <Icon name="webcam" size={26} className={webcam ? "text-fg" : "text-fg-faint"} />
        <span className="flex min-w-0 flex-1 flex-col">
          <span className="text-sm font-semibold text-fg">{t("Webcam")}</span>
          <span className="truncate text-2xs text-fg-subtle">{webcam?.name ?? (webcams.length === 0 ? t("None found") : t("Off"))}</span>
        </span>
        <Icon name="chevronDown" size={16} className="shrink-0 text-fg-muted" />
      </Menu>
    </section>
  );
}

/** While recording: the elapsed time, and Stop. */
function Recording({ recorder }: { recorder: RecorderState }) {
  const stopping = recorder.status === "stopping";
  return (
    <div className="flex h-full flex-col items-center justify-center gap-6 pb-12" aria-live="polite">
      <div className="flex items-center gap-2 text-base font-medium text-fg-muted">
        <span className={cn("size-3 rounded-full bg-record", recorder.paused ? "bg-fg-faint" : !stopping && "animate-pulse")} aria-hidden="true" />
        {stopping ? t("Finishing the recording") : recorder.paused ? t("Paused") : recorder.sourceLost ? t("The source was closed") : t("Recording")}
      </div>
      <div className="text-clock font-semibold text-fg tabular">{formatClock(recorder.elapsedMs)}</div>
      <div className="flex gap-3">
        <Button
          size="lg"
          icon={recorder.paused ? "play" : "pause"}
          className="min-w-40"
          disabled={stopping}
          onClick={() => {
            recorder.setPaused(!recorder.paused);
          }}
        >
          {recorder.paused ? t("Resume") : t("Pause")}
        </Button>
        <Button variant="record" size="lg" icon="stop" className="min-w-40" busy={stopping} onClick={recorder.stop}>
          {t("Stop recording")}
        </Button>
      </div>
      <p className="max-w-80 text-center text-xs text-fg-subtle">
        {recorder.microphoneLost && !stopping && (
          <span className="mb-2 block font-semibold text-danger">{t("The microphone is disconnected. Plug it back in to record your voice.")}</span>
        )}
        {recorder.webcamLost && !stopping && (
          <span className="mb-2 block font-semibold text-danger">{t("The webcam stopped. The screen is still being recorded.")}</span>
        )}
        {t("Closing the app also stops the recording and keeps it.")}
      </p>
    </div>
  );
}
