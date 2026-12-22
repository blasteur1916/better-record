import { memo } from "react";

import type { ZoomBlock } from "../../ipc";
import { formatScale, moveZoom, resizeZoom } from "../../lib/zooms";
import { BlockTrack, type TrackFrame } from "./BlockTrack";

type Props = TrackFrame & { zooms: readonly ZoomBlock[]; onChange: (zooms: ZoomBlock[]) => void };

const describe = (z: ZoomBlock) =>
  ({
    name: `Zoom ${formatScale(z.scale)}`,
    icon: z.style === "lens" ? "lens" : "zoomIn",
    text: formatScale(z.scale),
  }) as const;

/** The zooms, which never overlap. */
export const ZoomTrack = memo(function ZoomTrack({ zooms, ...rest }: Props) {
  return (
    <BlockTrack
      {...rest}
      blocks={zooms}
      describe={describe}
      move={moveZoom}
      resize={resizeZoom}
      empty={{ icon: "zoomIn", text: "No zooms yet" }}
      rowHeight={52}
      className="mt-3"
    />
  );
});
