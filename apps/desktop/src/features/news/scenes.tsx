import { motion } from "motion/react";

import { t } from "../../i18n";
import { appear, Icon, spring, type IconName } from "../../ui";
import { MockWindow, Wallpaper } from "../tour/scenes";

const loop = (duration: number) => ({ duration, repeat: Infinity, ease: "easeInOut" }) as const;

export function GifScene() {
  return (
    <>
      <Wallpaper />
      <motion.div className="absolute inset-0" animate={{ scale: [1, 1.12, 1] }} transition={loop(4)}>
        <MockWindow className="inset-x-[16%] top-[14%] bottom-[14%]" />
      </motion.div>
      <motion.span
        initial={{ opacity: 0, scale: 0.5 }}
        animate={{ opacity: 1, scale: 1 }}
        transition={{ ...spring, delay: 0.25 }}
        className="absolute right-[9%] bottom-[9%] rounded-2xl bg-accent px-6 py-3 text-[34px] leading-none font-bold tracking-[-0.03em] text-fg"
      >
        GIF
      </motion.span>
    </>
  );
}

/** Loudness of a sentence, a pause, and another one. */
const voice = [
  [34, 62, 88, 54, 76, 40, 66, 30],
  [6, 6, 6, 6, 6, 6, 6],
  [44, 80, 58, 92, 50, 70, 36, 60],
];

export function SilenceScene() {
  return (
    <div className="absolute inset-0 flex items-center justify-center px-[10%]">
      {voice.map((bars, part) => (
        <motion.div
          key={part}
          className="flex h-[46%] items-center overflow-hidden"
          {...(part === 1 && {
            animate: { width: ["28%", "28%", "0%", "0%", "28%"], opacity: [1, 1, 0, 0, 1] },
            transition: { ...loop(5), times: [0, 0.3, 0.45, 0.88, 1] },
          })}
        >
          {bars.map((h, i) => (
            <span
              key={i}
              style={{ height: `${h.toString()}%` }}
              className={part === 1 ? "mx-1 w-2.5 shrink-0 rounded-full bg-fg-subtle/50" : "mx-1 w-2.5 shrink-0 rounded-full bg-accent"}
            />
          ))}
        </motion.div>
      ))}
    </div>
  );
}

export function DrawScene() {
  const times = [0, 0.12, 0.5, 0.8, 0.95, 1];
  return (
    <>
      <Wallpaper />
      <MockWindow className="inset-x-[14%] top-[12%] bottom-[12%]" />
      <svg viewBox="0 0 160 90" className="absolute inset-0 size-full" fill="none">
        <motion.path
          d="M112 50c-2-13-24-17-40-12-17 5-22 20-8 28 15 8 44 5 49-9 2-6-1-11-6-14"
          stroke="var(--color-accent)"
          strokeWidth="2.6"
          strokeLinecap="round"
          initial={{ pathLength: 0 }}
          animate={{ pathLength: [0, 0, 1, 1, 1, 0], opacity: [0, 1, 1, 1, 0, 0] }}
          transition={{ ...loop(5), times }}
        />
      </svg>
      <motion.span
        initial={{ opacity: 0, y: 14 }}
        animate={{ opacity: 1, y: 0 }}
        transition={{ ...appear, delay: 0.2 }}
        className="absolute inset-x-0 bottom-[5%] mx-auto flex w-fit gap-2"
      >
        {["Ctrl", "Alt"].map((key) => (
          <span key={key} className="rounded-xl bg-panel px-4 py-2 text-base font-bold text-fg">
            {key}
          </span>
        ))}
      </motion.span>
    </>
  );
}

const soundTracks: readonly { icon: IconName; bars: readonly number[] }[] = [
  { icon: "microphone", bars: [20, 55, 80, 45, 70, 30, 12, 60, 90, 65, 40, 75, 50, 85, 35, 60, 25, 15] },
  { icon: "sound", bars: [45, 50, 40, 55, 48, 60, 52, 44, 58, 50, 62, 46, 54, 42, 56, 50, 45, 52] },
];

/** The two sounds, and a part of the first that gets muted. */
export function SoundScene() {
  return (
    <div className="absolute inset-0 flex flex-col justify-center gap-4 p-[8%]">
      {soundTracks.map(({ icon, bars }, track) => (
        <div key={icon} className="flex h-20 items-center gap-1.5 rounded-2xl bg-raised px-4 text-fg">
          <Icon name={icon} size={30} />
          {bars.map((height, i) => {
            const muted = track === 0 && i >= 8 && i <= 12;
            return (
              <motion.span
                key={i}
                className={muted ? "flex-1 rounded-full bg-accent" : "flex-1 rounded-full bg-fg-subtle"}
                initial={{ height: "6%" }}
                animate={{ height: muted ? [`6%`, `${height.toString()}%`, `${height.toString()}%`, "6%"] : `${height.toString()}%` }}
                transition={{ ...appear, delay: i * 0.02, ...(muted ? { duration: 1.8, times: [0, 0.2, 0.7, 1] } : {}) }}
              />
            );
          })}
        </div>
      ))}
    </div>
  );
}

export function FixedScene() {
  return (
    <div className="absolute inset-0 flex items-center justify-center">
      <motion.span
        initial={{ opacity: 0, scale: 0.4, rotate: -30 }}
        animate={{ opacity: 1, scale: 1, rotate: 0 }}
        transition={{ ...spring, stiffness: 180, damping: 15 }}
        className="flex size-36 items-center justify-center rounded-[36px] bg-accent text-fg"
      >
        <Icon name="check" size={92} />
      </motion.span>
    </div>
  );
}

/** The two forms: here, the picture is the buttons. */
export function TellScene({ onIdea, onBug }: { onIdea: () => void; onBug: () => void }) {
  const choices: readonly { icon: IconName; label: string; open: () => void }[] = [
    { icon: "sparkle", label: t("Suggest an idea"), open: onIdea },
    { icon: "report", label: t("Report a bug"), open: onBug },
  ];
  return (
    <div className="absolute inset-0 grid grid-cols-2 gap-4 p-[7%]">
      {choices.map(({ icon, label, open }, i) => (
        <motion.button
          key={icon}
          type="button"
          onClick={open}
          initial={{ opacity: 0, y: 18 }}
          animate={{ opacity: 1, y: 0 }}
          whileHover={{ scale: 1.02 }}
          whileTap={{ scale: 0.98 }}
          transition={{ ...appear, delay: 0.05 + i * 0.08 }}
          className="flex flex-col items-center justify-center gap-5 rounded-2xl bg-raised text-fg transition-colors hover:bg-hover"
        >
          <span className="flex size-20 items-center justify-center rounded-3xl bg-accent">
            <Icon name={icon} size={44} />
          </span>
          <span className="text-base font-semibold">{label}</span>
        </motion.button>
      ))}
    </div>
  );
}
