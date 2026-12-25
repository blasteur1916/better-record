import { AnimatePresence, motion } from "motion/react";
import { useEffect, useState, type ReactNode } from "react";

import { t } from "../../i18n";
import { appear, Button, cn, spring } from "../../ui";

export type Step = { title: string; text: string; scene: ReactNode };

type Props = {
  label: string;
  /** Above the titles. */
  badge?: string;
  steps: readonly Step[];
  /** The buttons of the last page. */
  end: ReactNode;
  onDone: () => void;
};

/** Pages to go through, each with its little film. */
export function Pages({ label, badge, steps, end, onDone }: Props) {
  const [at, setAt] = useState(0);
  const last = steps.length - 1;
  const step = steps[at];

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "ArrowRight") setAt((n) => Math.min(n + 1, last));
      else if (e.key === "ArrowLeft") setAt((n) => Math.max(n - 1, 0));
      else if (e.key === "Escape") onDone();
    };
    window.addEventListener("keydown", onKeyDown);
    return () => {
      window.removeEventListener("keydown", onKeyDown);
    };
  }, [last, onDone]);

  if (!step) return null;
  return (
    <section aria-label={label} className="flex h-full flex-col items-center justify-center gap-7 overflow-y-auto px-8 pt-2 pb-10">
      <AnimatePresence mode="wait" initial={false}>
        <motion.div
          key={at}
          initial={{ opacity: 0, x: 24 }}
          animate={{ opacity: 1, x: 0 }}
          exit={{ opacity: 0, x: -24, transition: { duration: 0.14 } }}
          transition={appear}
          className="flex w-full max-w-160 flex-col items-center gap-7 text-center"
        >
          <div className="relative aspect-video w-full max-w-[min(100%,72vh)] overflow-hidden rounded-card bg-panel">
            {step.scene}
          </div>
          <div aria-live="polite" className="flex min-h-28 flex-col items-center gap-2">
            {badge && <span className="mb-1 rounded-full bg-accent-soft px-3 py-1 text-xs font-semibold text-accent-text">{badge}</span>}
            <h1 className="text-[32px] leading-10 font-bold tracking-[-0.03em] text-fg">{step.title}</h1>
            <p className="mx-auto max-w-130 text-base text-balance text-fg-muted">{step.text}</p>
          </div>
        </motion.div>
      </AnimatePresence>

      <div className="grid w-full max-w-160 shrink-0 grid-cols-[minmax(0,1fr)_auto_minmax(0,1fr)] items-center">
        <div className="justify-self-start">
          {at === 0 ? (
            <Button variant="ghost" onClick={onDone}>
              {t("Skip")}
            </Button>
          ) : (
            <Button
              variant="ghost"
              icon="chevronLeft"
              onClick={() => {
                setAt(at - 1);
              }}
            >
              {t("Back")}
            </Button>
          )}
        </div>
        <div className="flex gap-1">
          {steps.map(({ title }, i) => (
            <button
              key={title}
              type="button"
              aria-label={title}
              aria-current={i === at ? "step" : undefined}
              onClick={() => {
                setAt(i);
              }}
              className="flex h-6 items-center px-1"
            >
              <motion.span
                animate={{ width: i === at ? 24 : 8 }}
                transition={spring}
                className={cn("block h-2 rounded-full transition-colors", i === at ? "bg-fg" : "bg-active")}
              />
            </button>
          ))}
        </div>
        <div className="flex gap-2 justify-self-end">
          {at < last ? (
            <Button
              variant="primary"
              onClick={() => {
                setAt(at + 1);
              }}
            >
              {t("Next")}
            </Button>
          ) : (
            end
          )}
        </div>
      </div>
    </section>
  );
}
