import { useEffect, useState } from "react";

import { t } from "../../i18n";
import { commands } from "../../ipc";
import { formatShortcut } from "../../lib/keys";
import { isMac } from "../../lib/system";
import { Button } from "../../ui";
import { Pages, type Step } from "./Pages";
import { ChooseScene, EditScene, RecordScene, ShareScene, WelcomeScene } from "./scenes";

type Props = {
  /** The tour is over, or was skipped. */
  onDone: () => void;
  onRecord: () => void;
};

/** How the app is used, in five pages: shown at the first start, and from the settings. */
export function TourView({ onDone, onRecord }: Props) {
  const [keys, setKeys] = useState<string | null>(null);
  useEffect(() => {
    void commands.recordShortcut().then(setKeys);
  }, []);

  const choose = t("Pick a screen or a single window. Your microphone, the computer's sound and your webcam are up to you.");
  const record = t("After a countdown, a small bar shows the time, with pause and stop.");
  const steps: readonly Step[] = [
    {
      title: t("Welcome to Better Record"),
      text: t("Record your screen, and the video comes out already edited. Here is how it works."),
      scene: <WelcomeScene />,
    },
    {
      title: t("Choose what to record"),
      text: isMac ? `${choose} ${t("The first time, macOS asks for your permission.")}` : choose,
      scene: <ChooseScene />,
    },
    {
      title: t("Record"),
      text: keys ? `${record} ${t("{keys} also starts and stops, from any app.", { keys: formatShortcut(keys) })}` : record,
      scene: <RecordScene />,
    },
    {
      title: t("The zooms are already there"),
      text: t("The video follows your clicks and what you type. In the editor, change the zooms, the background, the cursor, the cuts and the sound."),
      scene: <EditScene />,
    },
    {
      title: t("Export and share"),
      text: t("Save an MP4 or a GIF, wide or vertical, or get a link with your own Google Drive or Dropbox."),
      scene: <ShareScene />,
    },
  ];
  return (
    <Pages
      label={t("Tutorial")}
      steps={steps}
      onDone={onDone}
      end={
        <>
          <Button variant="ghost" onClick={onDone}>
            {t("Later")}
          </Button>
          <Button variant="primary" icon="record" onClick={onRecord}>
            {t("First recording")}
          </Button>
        </>
      }
    />
  );
}
