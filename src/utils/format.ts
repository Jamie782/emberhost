import type { Software, Status } from "@/types";

export const softwareName: Record<Software, string> = {
  vanilla: "Vanilla",
  paper: "Paper",
  purpur: "Purpur",
  fabric: "Fabric",
  quilt: "Quilt",
  forge: "Forge",
  neoforge: "NeoForge",
  velocity: "Velocity",
  custom: "Custom",
};

export const statusInfo: Record<Status, { label: string; color: string; pulse?: boolean }> = {
  running: { label: "Running", color: "var(--success)" },
  starting: { label: "Starting", color: "var(--warning)", pulse: true },
  restarting: { label: "Restarting", color: "var(--warning)", pulse: true },
  stopping: { label: "Stopping", color: "var(--orange)", pulse: true },
  stopped: { label: "Stopped", color: "var(--stopped)" },
  crashed: { label: "Crashed", color: "var(--error)" },
  failed: { label: "Failed", color: "var(--error)" },
  installing: { label: "Installing", color: "var(--info)", pulse: true },
  updating: { label: "Updating", color: "var(--info)", pulse: true },
};

export const isLive = (s: Status) => s === "running" || s === "starting" || s === "stopping" || s === "restarting";
export const isIdle = (s: Status) => s === "stopped" || s === "crashed" || s === "failed";

/** 3072 → "3 GB", 1536 → "1.5 GB", 768 → "768 MB" */
export function memory(mb: number): string {
  if (mb < 1024) return `${Math.round(mb)} MB`;
  const gb = mb / 1024;
  return `${gb >= 10 ? Math.round(gb) : +gb.toFixed(1)} GB`;
}

export function bytes(n: number): string {
  if (n < 1000) return `${n} B`;
  const units = ["KB", "MB", "GB", "TB"];
  let i = -1;
  do {
    n /= 1024;
    i++;
  } while (n >= 1000 && i < units.length - 1);
  return `${n >= 100 ? Math.round(n) : +n.toFixed(1)} ${units[i]}`;
}

export function duration(secs: number): string {
  secs = Math.max(0, Math.floor(secs));
  const d = Math.floor(secs / 86400);
  const h = Math.floor((secs % 86400) / 3600);
  const m = Math.floor((secs % 3600) / 60);
  if (d) return `${d}d ${h}h`;
  if (h) return `${h}h ${m}m`;
  if (m) return `${m}m ${secs % 60}s`;
  return `${secs}s`;
}

const date = new Intl.DateTimeFormat(undefined, { dateStyle: "medium" });
const time = new Intl.DateTimeFormat(undefined, { timeStyle: "short" });
export const formatDate = (v: string | number) => date.format(new Date(v));
export const formatTime = (v: string | number) => time.format(new Date(v));
export const dateTime = (v: string | number) => `${formatDate(v)}, ${formatTime(v)}`;
export const compact = (n: number) => new Intl.NumberFormat(undefined, { notation: "compact", maximumFractionDigits: 1 }).format(n);
export const plural = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;
export const words = (s: string) => s.replace(/[-_]/g, " ").replace(/^./, (c) => c.toUpperCase());

/** Tabs that make sense for each kind of server. */
export const contentLabel = (s: Software) =>
  s === "paper" || s === "purpur" || s === "velocity" ? "Plugins" : s === "vanilla" || s === "custom" ? null : "Mods";
