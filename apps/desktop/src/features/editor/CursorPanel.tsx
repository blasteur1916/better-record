import type { Appearance, SceneAssets } from "../../ipc";
import { Button, cn, Icon, Panel, Slider } from "../../ui";

type Props = {
  appearance: Appearance;
  cursors: SceneAssets["cursors"];
  onChange: (appearance: Appearance) => void;
};

/** The defaults of a new recording (`CursorStyle::default` in br-project). */
const defaults = { cursorPack: "graphite", cursorSize: 140 } as const;

/** How the recorded pointer is drawn: its style and its size. */
export function CursorPanel({ appearance, cursors, onChange }: Props) {
  const { cursorPack, cursorSize } = appearance;
  const choose = (pack: Appearance["cursorPack"]) => {
    onChange({ ...appearance, cursorPack: pack });
  };
  return (
    <Panel
      title="Cursor"
      className="h-full"
      action={
        <Button
          variant="ghost"
          size="sm"
          disabled={cursorPack === defaults.cursorPack && cursorSize === defaults.cursorSize}
          onClick={() => {
            onChange({ ...appearance, ...defaults });
          }}
        >
          Reset
        </Button>
      }
    >
      <div className="flex flex-col gap-6">
        <Slider
          label="Size"
          value={cursorSize}
          min={50}
          max={400}
          step={10}
          display={`${(cursorSize / 100).toFixed(1)}x`}
          onChange={(size) => {
            onChange({ ...appearance, cursorSize: size });
          }}
        />
        <div role="radiogroup" aria-label="Cursor style" className="grid grid-cols-2 gap-2.5">
          {cursors.map((c) => (
            <Tile
              key={c.pack}
              label={c.pack.charAt(0).toUpperCase() + c.pack.slice(1)}
              selected={c.pack === cursorPack}
              onSelect={() => {
                choose(c.pack);
              }}
            >
              <img src={c.arrow} alt="" draggable={false} className="size-13" />
              <img src={c.pointer} alt="" draggable={false} className="-ml-2 size-13" />
            </Tile>
          ))}
          <Tile
            label="As recorded"
            selected={cursorPack === "system"}
            onSelect={() => {
              choose("system");
            }}
          >
            <Icon name="display" size={30} className="text-fg-muted" />
          </Tile>
        </div>
      </div>
    </Panel>
  );
}

type TileProps = { label: string; selected: boolean; onSelect: () => void; children: React.ReactNode };

function Tile({ label, selected, onSelect, children }: TileProps) {
  return (
    <button
      type="button"
      role="radio"
      aria-checked={selected}
      onClick={onSelect}
      className={cn(
        "flex flex-col items-center gap-0.5 rounded-lg pt-2 pb-2.5 text-xs font-semibold transition-colors",
        selected ? "bg-accent-soft text-fg ring-2 ring-accent-hover ring-inset" : "bg-raised text-fg-muted hover:bg-hover hover:text-fg",
      )}
    >
      <span className="flex h-15 items-center justify-center">{children}</span>
      {label}
    </button>
  );
}
