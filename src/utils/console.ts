import type { ConsoleLine } from "@/types";

export const MAX_LINES = 5000;

/** Append live lines to a snapshot; both may contain the same few lines. */
export function mergeLines(have: ConsoleLine[], add: ConsoleLine[], max = MAX_LINES): ConsoleLine[] {
  const last = have.at(-1)?.seq ?? -1;
  const fresh = add.filter((l) => l.seq > last);
  if (!fresh.length) return have;
  const all = have.concat(fresh);
  return all.length > max ? all.slice(all.length - max) : all;
}
