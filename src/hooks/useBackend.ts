import { useEffect } from "react";
import { useQueryClient } from "@tanstack/react-query";
import { api } from "@/services/api";
import { killServer } from "@/services/actions";
import { on, toError } from "@/services/backend";
import { getServer, openDialog, toast, upsertServer, useApp } from "@/stores/app";
import type { CrashReport, Metrics, Preferences, Progress, Server, Tunnel } from "@/types";

/** Connects backend events to the store. Mounted once, at the root. */
export function useBackend() {
  const qc = useQueryClient();
  useEffect(() => {
    const set = useApp.setState;
    const subs = [
      on<Server>("server", upsertServer),
      on<string>("server-removed", (id) =>
        set((s) => ({ servers: s.servers.filter((x) => x.id !== id), selected: s.selected.filter((x) => x !== id), crashes: s.crashes.filter((c) => c.server_id !== id) })),
      ),
      on<Metrics>("metrics", (metrics) => set({ metrics })),
      on<CrashReport>("crash", (c) => {
        set((s) => ({ crashes: [c, ...s.crashes.filter((x) => x.server_id !== c.server_id)] }));
        void qc.invalidateQueries({ queryKey: ["crashes"] });
      }),
      on<string>("crash-dismissed", (id) => set((s) => ({ crashes: s.crashes.filter((c) => c.server_id !== id) }))),
      on<Progress>("progress", (p) => {
        set((s) => ({ progress: { ...s.progress, [p.id]: p } }));
        if (p.state === "failed" && useApp.getState().dialog?.kind !== "progress") toast("error", `${getServer(p.id)?.name ?? "Installation"} failed`, p.error ?? undefined);
      }),
      on<{ id: string; done: number; total: number; finished?: boolean }>("backup-progress", (p) =>
        set((s) => {
          const next = { ...s.backupProgress };
          if (p.finished) delete next[p.id];
          else next[p.id] = Math.min(1, p.done / Math.max(1, p.total));
          return { backupProgress: next };
        }),
      ),
      on<string>("backups", () => void qc.invalidateQueries({ queryKey: ["backups"] })),
      on<Tunnel>("tunnel", (t) => set((s) => ({ tunnels: { ...s.tunnels, [t.server_id]: t } }))),
      on<Preferences>("preferences", (prefs) => set({ prefs })),
      on<{ id: string; seconds: number }>("stop-timeout", (e) => void killServer(e.id, e.seconds)),
      on<{ live: number; stop: boolean }>("close-request", (e) => openDialog({ kind: "close", ...e })),
    ];
    void (async () => {
      try {
        // Listen first, then load, so nothing that happens in between is missed.
        await Promise.all(subs);
        const [prefs, info, servers, crashes] = await Promise.all([api.preferences(), api.info(), api.servers(), api.crashes(null, true)]);
        const latest = crashes.filter((c, i) => crashes.findIndex((o) => o.server_id === c.server_id) === i);
        set({ prefs, info, servers, crashes: latest, ready: true });
        if (prefs.auto_update_check && info.update_feed) {
          const u = await api.checkUpdates().catch(() => null);
          if (u?.newer) toast("info", `EmberHost ${u.latest} is available`, "Open Settings, About to get it.");
        }
      } catch (e) {
        toast("error", "EmberHost could not load its data", toError(e).message);
      }
    })();
    return () => subs.forEach((s) => void s.then((off) => off()));
  }, [qc]);
}
