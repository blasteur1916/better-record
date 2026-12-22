import type { ReactNode } from "react";

import { cn } from "./cn";

type Props = {
  title: string;
  /** Small controls next to the title (a refresh button...). */
  action?: ReactNode;
  className?: string;
  children: ReactNode;
};

/** A titled group inside a side panel. */
export function Section({ title, action, className, children }: Props) {
  return (
    <section className={cn("flex min-h-0 flex-col gap-2 px-4 py-3", className)} aria-label={title}>
      <header className="flex h-6 items-center justify-between">
        <h2 className="text-2xs font-medium tracking-wide text-fg-subtle uppercase">{title}</h2>
        {action}
      </header>
      {children}
    </section>
  );
}
