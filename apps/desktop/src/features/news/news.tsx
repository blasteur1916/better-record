import { t } from "../../i18n";
import type { Step } from "../tour/Pages";
import { DrawScene, FixedScene, GifScene, SilenceScene, SoundScene } from "./scenes";

/** `mouse`: only where the system tells where the mouse is. */
export type NewsPage = Step & { mouse?: boolean };

/** What each version brought: add an entry with every release. */
export const news: readonly { version: string; pages: readonly NewsPage[] }[] = [
  {
    version: "0.1.4",
    pages: [
      {
        title: t("The sound in the timeline"),
        text: t("See the microphone and the computer. Drag on a sound to choose a part, then mute it, lower it or raise it."),
        scene: <SoundScene />,
      },
    ],
  },
  {
    version: "0.1.3",
    pages: [
      {
        title: t("Export a GIF"),
        text: t("In Export, choose GIF. It plays by itself in a README, a chat or an issue, without sound."),
        scene: <GifScene />,
      },
      {
        title: t("Silences cut in one click"),
        text: t("In Cut, press Remove the silences. The pauses go away, and your clicks and typing stay."),
        scene: <SilenceScene />,
      },
      {
        title: t("Draw while recording"),
        text: t("Hold Ctrl and Alt and move the mouse to draw on the recording. It fades away by itself."),
        scene: <DrawScene />,
        mouse: true,
      },
      {
        title: t("Many bugs fixed"),
        text: t("Fewer lost images, clearer messages, and updates that say what they do."),
        scene: <FixedScene />,
      },
    ],
  },
];
