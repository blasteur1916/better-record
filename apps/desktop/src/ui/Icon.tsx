import type { SVGProps } from "react";

/**
 * Line icons drawn for this app on a 16 px grid, 1.5 px strokes. Decorative
 * by default (`aria-hidden`); label the control that holds them instead.
 */
const paths = {
  display: (
    <>
      <rect x="1.75" y="2.75" width="12.5" height="8.5" rx="1.25" />
      <path d="M5.5 13.25h5M8 11.25v2" />
    </>
  ),
  window: (
    <>
      <rect x="1.75" y="2.75" width="12.5" height="10.5" rx="1.25" />
      <path d="M1.75 5.75h12.5" />
    </>
  ),
  folder: <path d="M1.75 4.25c0-.69.56-1.25 1.25-1.25h3l1.5 1.5h5.5c.69 0 1.25.56 1.25 1.25v6c0 .69-.56 1.25-1.25 1.25H3c-.69 0-1.25-.56-1.25-1.25z" />,
  refresh: <path d="M13.25 8a5.25 5.25 0 1 1-1.54-3.71M13.25 2.75v2.5h-2.5" />,
  play: <path d="M4.75 3.1v9.8a.5.5 0 0 0 .76.43l7.84-4.9a.5.5 0 0 0 0-.86L5.51 2.67a.5.5 0 0 0-.76.43z" fill="currentColor" />,
  pause: (
    <>
      <rect x="4" y="3" width="2.5" height="10" rx="0.5" fill="currentColor" stroke="none" />
      <rect x="9.5" y="3" width="2.5" height="10" rx="0.5" fill="currentColor" stroke="none" />
    </>
  ),
  record: <circle cx="8" cy="8" r="4.25" fill="currentColor" stroke="none" />,
  stop: <rect x="4" y="4" width="8" height="8" rx="1.25" fill="currentColor" stroke="none" />,
  close: <path d="M4 4l8 8M12 4l-8 8" />,
  alert: (
    <>
      <path d="M8 1.75 14.5 13.5h-13z" />
      <path d="M8 6.25v3.25M8 11.5v.01" />
    </>
  ),
} as const;

export type IconName = keyof typeof paths;

type Props = { name: IconName; size?: number } & Omit<SVGProps<SVGSVGElement>, "children">;

export function Icon({ name, size = 16, ...rest }: Props) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 16 16"
      fill="none"
      stroke="currentColor"
      strokeWidth={1.5}
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
      focusable="false"
      {...rest}
    >
      {paths[name]}
    </svg>
  );
}
