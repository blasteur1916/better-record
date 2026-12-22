import { useEffect } from "react";

import type { SourceRef, Sources } from "../../ipc";
import { Callout, IconButton, OptionRow, Section, SegmentedControl, Spinner } from "../../ui";

type Kind = SourceRef["kind"];

type Props = {
  sources: Sources | null;
  loading: boolean;
  error: string | null;
  onRefresh: () => void;
  kind: Kind;
  onKindChange: (kind: Kind) => void;
  selected: SourceRef | null;
  onSelect: (source: SourceRef | null) => void;
  disabled: boolean;
};

const kinds = [
  { value: "display", label: "Display", icon: "display" },
  { value: "window", label: "Window", icon: "window" },
] as const;

export function SourcePicker({
  sources,
  loading,
  error,
  onRefresh,
  kind,
  onKindChange,
  selected,
  onSelect,
  disabled,
}: Props) {
  // Keep a valid selection: the primary display by default, and nothing
  // once the selected window is gone.
  useEffect(() => {
    if (!sources) return;
    const list = kind === "display" ? sources.displays : sources.windows;
    const still = selected?.kind === kind && list.some((s) => s.id === selected.id);
    if (still) return;
    const first = kind === "display" ? (sources.displays.find((d) => d.primary) ?? sources.displays[0]) : undefined;
    onSelect(first ? { kind, id: first.id } : null);
  }, [sources, kind, selected, onSelect]);

  const isSelected = (id: string) => selected?.kind === kind && selected.id === id;

  return (
    <Section
      title="Source"
      className="flex-1"
      action={
        <IconButton icon="refresh" label="Refresh sources" size="sm" onClick={onRefresh} disabled={loading || disabled} />
      }
    >
      <SegmentedControl label="Source type" options={kinds} value={kind} onChange={onKindChange} disabled={disabled} />
      {error && <Callout tone="danger">{error}</Callout>}
      <div role="listbox" aria-label={kind === "display" ? "Displays" : "Windows"} className="-mx-1 flex min-h-0 flex-1 flex-col gap-0.5 overflow-y-auto px-1">
        {loading && !sources ? (
          <div className="flex items-center gap-2 px-2 py-3 text-xs text-fg-subtle">
            <Spinner size={12} /> Looking for sources
          </div>
        ) : kind === "display" ? (
          sources?.displays.map((d) => (
            <OptionRow
              key={d.id}
              icon="display"
              title={d.name || "Display"}
              detail={`${d.width} × ${d.height} · ${d.scalePercent}%${d.refreshHz ? ` · ${d.refreshHz} Hz` : ""}${d.primary ? " · Primary" : ""}`}
              selected={isSelected(d.id)}
              disabled={disabled}
              onSelect={() => {
                onSelect({ kind: "display", id: d.id });
              }}
            />
          ))
        ) : sources?.windows.length === 0 ? (
          <p className="px-2 py-3 text-xs text-fg-subtle">No window to record. Open one, then refresh.</p>
        ) : (
          sources?.windows.map((w) => (
            <OptionRow
              key={w.id}
              icon="window"
              title={w.title}
              detail={`${w.app ?? "Unknown app"} · ${w.width} × ${w.height}`}
              selected={isSelected(w.id)}
              disabled={disabled}
              onSelect={() => {
                onSelect({ kind: "window", id: w.id });
              }}
            />
          ))
        )}
      </div>
    </Section>
  );
}
