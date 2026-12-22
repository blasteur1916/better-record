import { getVersion } from "@tauri-apps/api/app";
import { useEffect, useState, type ReactNode } from "react";

import { Button, Icon, Toggle, type IconName } from "../../ui";
import type { Settings } from "./useSettings";

type Props = { settings: Settings; folder: string | null; onRevealFolder: (() => void) | null };

export function SettingsView({ settings, folder, onRevealFolder }: Props) {
  const [version, setVersion] = useState("");
  useEffect(() => {
    void getVersion().then(setVersion);
  }, []);
  return (
    <div className="h-full overflow-y-auto">
      <div className="mx-auto flex max-w-160 flex-col gap-7 px-8 pt-8 pb-10">
        <h1 className="text-hero font-bold tracking-[-0.035em] text-fg">Settings</h1>
        <div className="flex flex-col divide-y divide-fg/[0.07] rounded-card bg-fg/[0.05] px-5 ring-1 ring-fg/[0.08] ring-inset">
          <Row icon="folder" title="Recordings folder" detail={folder ?? "Not available"}>
            {onRevealFolder && (
              <Button size="sm" onClick={onRevealFolder}>
                Show
              </Button>
            )}
          </Row>
          <Row icon="sparkle" title="Animations" detail="Movement of pages and buttons">
            <Toggle label="Animations" checked={settings.animations} onChange={settings.setAnimations} />
          </Row>
          <Row icon="timer" title="Countdown" detail="3, 2, 1 before a recording starts">
            <Toggle label="Countdown" checked={settings.countdown} onChange={settings.setCountdown} />
          </Row>
          <Row icon="info" title="Better Record" detail={version && `Version ${version}`} />
        </div>
      </div>
    </div>
  );
}

function Row({ icon, title, detail, children }: { icon: IconName; title: string; detail: string; children?: ReactNode }) {
  return (
    <div className="flex items-center gap-4 py-4">
      <span className="flex size-10 shrink-0 items-center justify-center rounded-lg bg-fg/10 text-fg">
        <Icon name={icon} size={24} />
      </span>
      <span className="flex min-w-0 flex-1 flex-col">
        <span className="text-base font-semibold text-fg">{title}</span>
        <span className="truncate text-xs text-fg-subtle">{detail}</span>
      </span>
      {children}
    </div>
  );
}
