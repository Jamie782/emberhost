import { create } from "zustand";
import type { AppInfo, CrashReport, Metrics, Preferences, Progress, Route, Server, Tab, Tunnel } from "@/types";
import type { ReactNode } from "react";

export interface Toast {
  id: number;
  kind: "info" | "success" | "error";
  title: string;
  body?: string;
}
export interface MenuItem {
  label: string;
  icon?: ReactNode;
  onClick?: () => void;
  disabled?: boolean;
  danger?: boolean;
  separator?: boolean;
}
export interface Confirm {
  title: string;
  body: ReactNode;
  confirm: string;
  danger?: boolean;
  /** Ask for text, for example a new name. */
  input?: { label: string; value: string; placeholder?: string };
  checkbox?: { label: string; checked: boolean };
  resolve: (r: { ok: boolean; text: string; checked: boolean }) => void;
}
export type Dialog =
  | { kind: "create" }
  | { kind: "import"; zip: boolean }
  | { kind: "restore" }
  | { kind: "duplicate"; id?: string }
  | { kind: "version"; id: string }
  | { kind: "eula"; id: string }
  | { kind: "progress"; id: string }
  | { kind: "close"; live: number; stop: boolean };

interface State {
  ready: boolean;
  servers: Server[];
  metrics: Metrics;
  crashes: CrashReport[];
  progress: Record<string, Progress>;
  backupProgress: Record<string, number>;
  tunnels: Record<string, Tunnel>;
  prefs: Preferences | null;
  info: AppInfo | null;

  route: Route;
  selected: string[];
  dialog: Dialog | null;
  palette: boolean;
  confirm: Confirm | null;
  menu: { x: number; y: number; items: MenuItem[]; width?: number } | null;
  toasts: Toast[];
  /** Describes unsaved work that leaving the page would lose. */
  dirty: string | null;
}

export const useApp = create<State>(() => ({
  ready: false,
  servers: [],
  metrics: { servers: {}, memory_used: 0 },
  crashes: [],
  progress: {},
  backupProgress: {},
  tunnels: {},
  prefs: null,
  info: null,
  route: { page: "overview" },
  selected: [],
  dialog: null,
  palette: false,
  confirm: null,
  menu: null,
  toasts: [],
  dirty: null,
}));

const { setState: set, getState: get } = useApp;

let nextToast = 1;
export function toast(kind: Toast["kind"], title: string, body?: string) {
  const id = nextToast++;
  set((s) => ({ toasts: [...s.toasts.slice(-3), { id, kind, title, body }] }));
  setTimeout(() => dismissToast(id), kind === "error" ? 9000 : 4500);
}
export const dismissToast = (id: number) => set((s) => ({ toasts: s.toasts.filter((t) => t.id !== id) }));

export function ask(c: Omit<Confirm, "resolve">): Promise<{ ok: boolean; text: string; checked: boolean }> {
  get().confirm?.resolve({ ok: false, text: "", checked: false });
  return new Promise((resolve) =>
    set({
      confirm: {
        ...c,
        resolve: (r) => {
          set({ confirm: null });
          resolve(r);
        },
      },
    }),
  );
}

export async function navigate(route: Route) {
  const { dirty } = get();
  if (dirty) {
    const r = await ask({ title: "Discard unsaved changes?", body: dirty, confirm: "Discard changes", danger: true });
    if (!r.ok) return false;
  }
  set({ route, dirty: null, menu: null, palette: false });
  return true;
}
export const openServer = (id: string, tab: Tab = "dashboard", path?: string) => navigate({ page: "server", id, tab, path });
export const openDialog = (dialog: Dialog | null) => set({ dialog, menu: null, palette: false });
export const openMenu = (x: number, y: number, items: MenuItem[], width?: number) => set({ menu: { x, y, items, width } });

export function upsertServer(s: Server) {
  set((st) => {
    const i = st.servers.findIndex((x) => x.id === s.id);
    return { servers: i < 0 ? [...st.servers, s] : st.servers.with(i, s) };
  });
}
export const useServer = (id: string) => useApp((s) => s.servers.find((x) => x.id === id));
export const getServer = (id: string) => get().servers.find((x) => x.id === id);
