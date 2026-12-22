import type { Appearance, SceneBackground } from "../../ipc";
import { Button, cn, ColorField, Panel, SegmentedControl, Slider, Swatch } from "../../ui";
import { gradients, sameBackground, solids, toCss } from "./scenes";

type Props = { appearance: Appearance; wallpapers: readonly string[]; onChange: (appearance: Appearance) => void };

type Kind = SceneBackground["kind"];

const kinds = [
  { value: "wallpaper", label: "Images" },
  { value: "gradient", label: "Gradients" },
  { value: "solid", label: "Colors" },
] as const;

/** The defaults of a new recording (`Edit::default` in br-project). */
const defaults: Pick<Appearance, "background" | "padding" | "cornerRadius" | "shadowOpacity" | "shadowBlur"> = {
  background: { kind: "wallpaper", name: "dusk" },
  padding: 80,
  cornerRadius: 12,
  shadowOpacity: 450,
  shadowBlur: 30,
};

const percent = (perMille: number) => `${(perMille / 10).toFixed(perMille % 10 === 0 ? 0 : 1)}%`;

/** What surrounds the recording: background, frame, shadow. */
export function ScenePanel({ appearance, wallpapers, onChange }: Props) {
  const { background } = appearance;
  const set = (change: Partial<Appearance>) => {
    onChange({ ...appearance, ...change });
  };
  const pictures = wallpapers.map((name) => ({
    name: name.charAt(0).toUpperCase() + name.slice(1),
    background: { kind: "wallpaper", name } as const,
  }));
  const presets = { wallpaper: pictures, gradient: gradients, solid: solids }[background.kind];
  const setKind = (kind: Kind) => {
    const first = { wallpaper: pictures, gradient: gradients, solid: solids }[kind][0];
    if (kind !== background.kind && first) set({ background: first.background });
  };
  const isDefault =
    sameBackground(background, defaults.background) &&
    (["padding", "cornerRadius", "shadowOpacity", "shadowBlur"] as const).every(
      (k) => appearance[k] === defaults[k],
    );

  return (
    <Panel
      title="Scene"
      className="h-full"
      action={
        <Button
          variant="ghost"
          size="sm"
          disabled={isDefault}
          onClick={() => {
            set(defaults);
          }}
        >
          Reset
        </Button>
      }
    >
      <Group title="Background">
        <SegmentedControl label="Background type" options={kinds} value={background.kind} onChange={setKind} />
        <div role="radiogroup" aria-label="Background" className={cn("grid gap-2", background.kind === "wallpaper" ? "grid-cols-3" : "grid-cols-5")}>
          {presets.map((p) => (
            <Swatch
              key={p.name}
              label={p.name}
              wide={background.kind === "wallpaper"}
              background={toCss(p.background)}
              selected={sameBackground(p.background, background)}
              onSelect={() => {
                set({ background: p.background });
              }}
            />
          ))}
        </div>
        {background.kind === "solid" ? (
          <ColorField
            label="Color"
            value={background.color}
            onChange={(color) => {
              set({ background: { kind: "solid", color } });
            }}
          />
        ) : background.kind === "gradient" ? (
          <>
            <div className={cn("grid gap-2", background.stops.length === 3 ? "grid-cols-3" : "grid-cols-2")}>
              {background.stops.map((s, i) => (
                <ColorField
                  key={i}
                  label={`Gradient color ${(i + 1).toString()}`}
                  value={s.color}
                  onChange={(color) => {
                    const stops = background.stops.map((t, j) => (j === i ? { ...t, color } : t));
                    set({ background: { ...background, stops } });
                  }}
                />
              ))}
            </div>
            <Slider
              label="Angle"
              value={background.angle}
              max={359}
              display={`${background.angle.toString()}°`}
              onChange={(angle) => {
                set({ background: { ...background, angle } });
              }}
            />
          </>
        ) : null}
      </Group>

      <Group title="Frame">
        <Slider label="Padding" value={appearance.padding} max={250} step={5} display={percent(appearance.padding)} onChange={(padding) => { set({ padding }); }} />
        <Slider label="Corners" value={appearance.cornerRadius} max={100} step={2} display={percent(appearance.cornerRadius)} onChange={(cornerRadius) => { set({ cornerRadius }); }} />
        <Slider label="Shadow" value={appearance.shadowOpacity} max={1000} step={10} display={percent(appearance.shadowOpacity)} onChange={(shadowOpacity) => { set({ shadowOpacity }); }} />
        <Slider label="Softness" value={appearance.shadowBlur} max={100} step={2} display={percent(appearance.shadowBlur)} onChange={(shadowBlur) => { set({ shadowBlur }); }} />
      </Group>
    </Panel>
  );
}

function Group({ title, children }: { title: string; children: React.ReactNode }) {
  return (
    <section aria-label={title} className="flex flex-col gap-4 py-3 first:pt-0 last:pb-0">
      <h3 className="text-sm font-semibold text-fg">{title}</h3>
      {children}
    </section>
  );
}
