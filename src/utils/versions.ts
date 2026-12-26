import type { Version } from "@/types";

/** The release line a version belongs to: 1.21.11 is in 1.21, 25w14a in 2025 snapshots. */
export function lineOf(id: string): string {
  const week = /^(\d\d)w\d\d/.exec(id);
  if (week) return `Snapshots 20${week[1]}`;
  return /^\d+\.\d+/.exec(id)?.[0] ?? "Other";
}

export interface Line {
  name: string;
  versions: Version[];
}

/** Group versions by release line, keeping the newest-first order they came in. */
export function groupVersions(versions: Version[]): Line[] {
  const lines = new Map<string, Version[]>();
  for (const v of versions) {
    const k = lineOf(v.id);
    const l = lines.get(k);
    if (l) l.push(v);
    else lines.set(k, [v]);
  }
  return [...lines].map(([name, versions]) => ({ name, versions }));
}
