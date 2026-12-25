import { t } from "../../i18n";
import { Button } from "../../ui";
import { Pages } from "../tour/Pages";
import type { NewsPage } from "./news";
import { TellScene } from "./scenes";
import type { News } from "./useNews";

type Props = {
  news: News;
  /** Wayland tells neither where the mouse is nor which keys are held. */
  tellsMouse: boolean;
  onIdea: () => void;
  onBug: () => void;
};

/** What the new version brings, shown once after an update, and a way to answer. */
export function NewsView({ news: { version, entries, done }, tellsMouse, onIdea, onBug }: Props) {
  const steps: NewsPage[] = entries.flatMap((e) => e.pages).filter((p) => tellsMouse || !p.mouse);
  return (
    <Pages
      label={t("What's new")}
      badge={t("New in {version}", { version })}
      steps={[
        ...steps,
        {
          title: t("What would you like next?"),
          text: t("Send an idea or a bug. A form opens on GitHub, and nothing is sent without you."),
          scene: <TellScene onIdea={onIdea} onBug={onBug} />,
        },
      ]}
      end={
        <Button variant="primary" onClick={done}>
          {t("Start")}
        </Button>
      }
      onDone={done}
    />
  );
}
