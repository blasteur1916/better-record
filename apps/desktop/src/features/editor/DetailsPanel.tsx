import type { ProjectInfo } from "../../ipc";
import { editedDuration } from "../../lib/clips";
import { formatDate, formatDuration } from "../../lib/time";
import { Badge, Button, Field, Panel } from "../../ui";

type Props = { project: ProjectInfo; onReveal: () => void };

/** What was recorded, and where the recording is. */
export function DetailsPanel({ project, onReveal }: Props) {
  const clicks = project.events.filter((e) => e.kind === "click").length;
  const shortcuts = project.events.length - clicks;
  return (
    <Panel title="Details" className="h-full" action={project.recovered ? <Badge tone="warning">Recovered</Badge> : undefined}>
      <dl className="flex flex-col divide-y divide-line">
        <div className="pb-2">
          <Field label="Source">{project.source}</Field>
          <Field label="Recorded">{formatDate(project.createdAt)}</Field>
          <Field label="Length">{formatDuration(editedDuration(project.clips))}</Field>
        </div>
        <div className="py-2">
          <Field label="Resolution">
            {project.width} × {project.height}
          </Field>
          <Field label="Frame rate">{project.fps} fps</Field>
          <Field label="Decoding">{project.hardwareDecoding ? "Hardware" : "Software"}</Field>
        </div>
        <div className="py-2">
          <Field label="Clicks">{clicks}</Field>
          <Field label="Shortcuts">{shortcuts}</Field>
        </div>
      </dl>
      {project.recovered && (
        <p className="pt-2 text-2xs leading-4 text-fg-subtle">
          The app stopped during this recording. Everything that reached the disk was kept.
        </p>
      )}
      <div className="mt-auto flex flex-col gap-2 pt-4">
        <p className="truncate text-2xs text-fg-faint" title={project.path}>
          {project.path}
        </p>
        <Button icon="folder" size="sm" onClick={onReveal}>
          Show in folder
        </Button>
      </div>
    </Panel>
  );
}
