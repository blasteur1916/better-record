import type { ClipBlock, SoundSettings } from "../../ipc";
import { shownAt } from "../../lib/clips";
import type { SoundTrackName } from "../../lib/sounds";
import { formatTime } from "../../lib/time";
import { Button, Icon, Panel, SegmentedControl, Slider, Toggle } from "../../ui";
import { t } from "../../i18n";

type Props = {
  sound: SoundSettings;
  hasSystem: boolean;
  hasMicrophone: boolean;
  clips: readonly ClipBlock[];
  selected: string | null;
  onSelect: (id: string | null) => void;
  onChange: (sound: SoundSettings) => void;
  /** Adds a part at the playhead. */
  onAdd: (track: SoundTrackName) => void;
  onRemove: (id: string) => void;
};

const names = {
  microphone: { label: t("Microphone"), icon: "microphone" },
  system: { label: t("Computer"), icon: "sound" },
} as const;

const volumes = [0, 50, 100, 150].map((v) => ({ value: v.toString(), label: v === 0 ? t("Mute") : `${v.toString()}%` }));

const percent = (v: number) => (v === 0 ? t("Off") : `${v.toString()}%`);

/** How the recorded sounds are mixed, or the volume of the selected part. */
export function SoundPanel({ sound, hasSystem, hasMicrophone, clips, selected, onSelect, onChange, onAdd, onRemove }: Props) {
  if (!hasSystem && !hasMicrophone) {
    return (
      <Panel title={t("Sound")} className="h-full">
        <p className="text-xs text-fg-subtle">
          {t("This recording has no sound. Turn on the computer sound or a microphone before you record.")}
        </p>
      </Panel>
    );
  }
  const part = sound.levels.find((l) => l.id === selected);
  if (part) {
    const set = (volume: number) => {
      onChange({ ...sound, levels: sound.levels.map((l) => (l.id === part.id ? { ...l, volume } : l)) });
    };
    return (
      <Panel
        title={names[part.track].label}
        className="h-full"
        action={
          <Button variant="ghost" size="sm" onClick={() => { onSelect(null); }}>
            {t("Done")}
          </Button>
        }
      >
        <div className="flex flex-col gap-6">
          <Slider label={t("Volume of this part")} value={part.volume} max={200} step={5} display={part.volume === 0 ? t("Muted") : `${part.volume.toString()}%`} onChange={set} />
          <SegmentedControl label={t("Volume of this part")} options={volumes} value={part.volume.toString()} onChange={(v) => { set(Number(v)); }} />
          <p className="text-xs text-fg-subtle">{t("Drag its ends in the timeline to make it longer or shorter.")}</p>
          <Button icon="trash" onClick={() => { onRemove(part.id); }}>
            {t("Back to the usual volume")}
          </Button>
        </div>
      </Panel>
    );
  }
  const tracks = [...(hasMicrophone ? (["microphone"] as const) : []), ...(hasSystem ? (["system"] as const) : [])];
  return (
    <Panel title={t("Sound")} className="h-full">
      <div className="flex flex-col gap-6">
        {hasSystem && (
          <Slider
            label={t("Computer")}
            value={sound.systemVolume}
            max={200}
            step={5}
            display={percent(sound.systemVolume)}
            onChange={(systemVolume) => { onChange({ ...sound, systemVolume }); }}
          />
        )}
        {hasMicrophone && (
          <>
            <Slider
              label={t("Microphone")}
              value={sound.microphoneVolume}
              max={200}
              step={5}
              display={percent(sound.microphoneVolume)}
              onChange={(microphoneVolume) => { onChange({ ...sound, microphoneVolume }); }}
            />
            <div className="flex items-center justify-between gap-4">
              <span className="flex flex-col gap-1">
                <span className="text-xs font-medium text-fg">{t("Reduce noise")}</span>
                <span className="text-xs text-fg-subtle">{t("Fans, hiss and keyboard behind your voice.")}</span>
              </span>
              <Toggle
                label={t("Reduce noise")}
                checked={sound.noiseReduction}
                onChange={(noiseReduction) => { onChange({ ...sound, noiseReduction }); }}
              />
            </div>
            <div className="flex items-center justify-between gap-4">
              <span className="flex flex-col gap-1">
                <span className="text-xs font-medium text-fg">{t("Enhance voice")}</span>
                <span className="text-xs text-fg-subtle">{t("Clearer, with an even volume.")}</span>
              </span>
              <Toggle
                label={t("Enhance voice")}
                checked={sound.enhanceVoice}
                onChange={(enhanceVoice) => { onChange({ ...sound, enhanceVoice }); }}
              />
            </div>
          </>
        )}
        {hasSystem && hasMicrophone && (
          <div className="flex flex-col gap-2">
            <Slider
              label={t("Lower the computer when I speak")}
              value={sound.ducking}
              max={100}
              step={5}
              display={percent(sound.ducking)}
              onChange={(ducking) => { onChange({ ...sound, ducking }); }}
            />
          </div>
        )}
        <section aria-label={t("Volume of a part")} className="flex flex-col gap-2">
          <h3 className="mb-1 text-xs font-medium text-fg">{t("Volume of a part")}</h3>
          <p className="mb-1 text-xs text-fg-subtle">{t("Drag on a sound in the timeline to choose a part. Or add one at the playhead:")}</p>
          {tracks.map((track) => (
            <Button key={track} icon={names[track].icon} onClick={() => { onAdd(track); }}>
              {names[track].label}
            </Button>
          ))}
          {sound.levels.map((l) => {
            const at = shownAt(clips, l.startMs);
            return (
              <button
                key={l.id}
                type="button"
                onClick={() => { onSelect(l.id); }}
                className="flex h-10 items-center gap-3 rounded-md px-2 text-xs font-medium text-fg transition-colors hover:bg-raised"
              >
                <Icon name={names[l.track].icon} size={18} />
                <span className="flex-1 text-left">{l.volume === 0 ? t("Muted") : `${l.volume.toString()}%`}</span>
                <span className="text-fg-subtle tabular">{at === null ? t("Cut out") : formatTime(at)}</span>
              </button>
            );
          })}
        </section>
      </div>
    </Panel>
  );
}
