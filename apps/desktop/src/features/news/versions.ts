/** Negative when `a` is older than `b`. */
export function compareVersions(a: string, b: string): number {
  const [x, y] = [a, b].map((v) => v.split(/[.-]/).map((n) => Number.parseInt(n, 10) || 0));
  for (let i = 0; i < 3; i++) {
    const d = (x?.[i] ?? 0) - (y?.[i] ?? 0);
    if (d !== 0) return d;
  }
  return 0;
}

/**
 * What to show to someone who saw the news up to `seen` and now has `version`,
 * newest first. Those who had no news yet only get the last ones.
 */
export function newsSince<T extends { version: string }>(news: readonly T[], seen: string | null, version: string): T[] {
  const out = news.filter((n) => compareVersions(n.version, version) <= 0).sort((a, b) => compareVersions(b.version, a.version));
  return seen === null ? out.slice(0, 1) : out.filter((n) => compareVersions(n.version, seen) > 0);
}
