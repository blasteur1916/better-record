import type { SoundSettings } from "../../ipc";
import { Panel, Slider, Toggle } from "../../ui";

type Props = {
  sound: SoundSettings;
  hasSystem: boolean;
  hasMicrophone: boolean;
  onChange: (sound: SoundSettings) => void;
};

const percent = (v: number) => (v === 0 ? "Off" : `${v.toString()}%`);

/** How the recorded sounds are mixed. */
export function SoundPanel({ sound, hasSystem, hasMicrophone, onChange }: Props) {
  if (!hasSystem && !hasMicrophone) {
    return (
      <Panel title="Sound" className="h-full">
        <p className="text-xs text-fg-subtle">
          This recording has no sound. Turn on the computer sound or a microphone before you record.
        </p>
      </Panel>
    );
  }
  return (
    <Panel title="Sound" className="h-full">
      <div className="flex flex-col gap-6">
        {hasSystem && (
          <Slider
            label="Computer"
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
              label="Microphone"
              value={sound.microphoneVolume}
              max={200}
              step={5}
              display={percent(sound.microphoneVolume)}
              onChange={(microphoneVolume) => { onChange({ ...sound, microphoneVolume }); }}
            />
            <div className="flex items-center justify-between gap-4">
              <span className="flex flex-col gap-1">
                <span className="text-xs font-medium text-fg">Reduce noise</span>
                <span className="text-xs text-fg-subtle">Fans, hiss and keyboard behind your voice.</span>
              </span>
              <Toggle
                label="Reduce noise"
                checked={sound.noiseReduction}
                onChange={(noiseReduction) => { onChange({ ...sound, noiseReduction }); }}
              />
            </div>
            <div className="flex items-center justify-between gap-4">
              <span className="flex flex-col gap-1">
                <span className="text-xs font-medium text-fg">Enhance voice</span>
                <span className="text-xs text-fg-subtle">Clearer, with an even volume.</span>
              </span>
              <Toggle
                label="Enhance voice"
                checked={sound.enhanceVoice}
                onChange={(enhanceVoice) => { onChange({ ...sound, enhanceVoice }); }}
              />
            </div>
          </>
        )}
        {hasSystem && hasMicrophone && (
          <div className="flex flex-col gap-2">
            <Slider
              label="Lower the computer when I speak"
              value={sound.ducking}
              max={100}
              step={5}
              display={percent(sound.ducking)}
              onChange={(ducking) => { onChange({ ...sound, ducking }); }}
            />
          </div>
        )}
      </div>
    </Panel>
  );
}
