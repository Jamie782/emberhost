import { api } from "./api";
import { toError } from "./backend";
import { ask, getServer, navigate, openDialog, openServer, toast, useApp } from "@/stores/app";
import type { Preferences } from "@/types";
import { isIdle, isLive, memory, plural } from "@/utils/format";

/** Run something, showing failures to the person instead of dropping them. */
export async function attempt<T>(what: string, f: () => Promise<T>, done?: string): Promise<T | undefined> {
  try {
    const r = await f();
    if (done) toast("success", done);
    return r;
  } catch (e) {
    const { code, message } = toError(e);
    if (code !== "cancelled") toast("error", what, message);
    return undefined;
  }
}

async function enoughMemory(ids: string[]): Promise<boolean> {
  const sys = useApp.getState().info?.system;
  if (!sys) return true;
  const want = await api.memoryPlan(ids).catch(() => 0);
  if (want <= sys.budget_mb) return true;
  const r = await ask({
    title: "This may be more memory than you have",
    body: `Running servers could use up to ${memory(want)} together. The safe limit on this computer is ${memory(sys.budget_mb)}, so it may become slow or a server may crash.`,
    confirm: "Start anyway",
  });
  return r.ok;
}

async function startOne(id: string) {
  try {
    await api.start(id);
  } catch (e) {
    const { code, message } = toError(e);
    const s = getServer(id);
    if (code === "eula") return openDialog({ kind: "eula", id });
    if (code === "orphan") return void endLeftover(id);
    toast("error", `${s?.name ?? "The server"} did not start`, message);
  }
}

export async function startServers(ids: string[]) {
  const list = ids.filter((id) => {
    const s = getServer(id);
    return s && isIdle(s.status) && s.launch && !s.busy;
  });
  if (!list.length || !(await enoughMemory(list))) return;
  for (const id of list) await startOne(id);
}
export const startServer = (id: string) => startServers([id]);

export async function stopServers(ids: string[]) {
  const list = ids.filter((id) => ["running", "starting"].includes(getServer(id)?.status ?? ""));
  const players = list.reduce((n, id) => n + (getServer(id)?.players ?? 0), 0);
  if (players) {
    const r = await ask({ title: "Stop while people are playing?", body: `${plural(players, "player")} will be disconnected. Their progress is saved.`, confirm: "Stop" });
    if (!r.ok) return;
  }
  await Promise.all(list.map((id) => attempt("The server did not stop", () => api.stop(id))));
}
export const stopServer = (id: string) => stopServers([id]);

export async function restartServers(ids: string[]) {
  await Promise.all(
    ids.filter((id) => getServer(id)?.status === "running").map((id) => attempt("The server did not restart", () => api.restart(id))),
  );
}

export async function killServer(id: string, seconds?: number) {
  const name = getServer(id)?.name ?? "The server";
  const r = await ask({
    title: seconds ? `${name} is taking a long time to stop` : `End ${name} by force?`,
    body: `${seconds ? `It has not stopped after ${seconds} seconds. It may still be saving. ` : ""}Ending the process now loses anything that has not been saved and can damage the world.`,
    confirm: "End process",
    danger: true,
  });
  if (r.ok) await attempt("The process could not be ended", () => api.kill(id));
}

async function endLeftover(id: string) {
  const r = await ask({
    title: `${getServer(id)?.name} is already running`,
    body: "It was started in an earlier EmberHost session that ended unexpectedly, so EmberHost can no longer talk to it. You can stop it in game with /stop, or end the process here. Ending it loses anything that has not been saved.",
    confirm: "End process",
    danger: true,
  });
  if (r.ok) await attempt("The process could not be ended", () => api.kill(id), "Process ended");
}

export async function backupServers(ids: string[], worldOnly = false) {
  for (const id of ids) {
    const s = getServer(id);
    if (s) await attempt(`${s.name} was not backed up`, () => api.createBackup(id, worldOnly), `${s.name} backed up`);
  }
}

export async function renameServer(id: string) {
  const s = getServer(id);
  if (!s) return;
  const r = await ask({ title: "Rename server", body: "Its folder keeps its current name.", confirm: "Rename", input: { label: "Name", value: s.name } });
  if (r.ok) await attempt("The server was not renamed", () => api.updateServer(id, { name: r.text }));
}

export async function removeServer(id: string) {
  const s = getServer(id);
  if (!s) return;
  const r = await ask({
    title: `Remove ${s.name}?`,
    body: s.owns_dir
      ? "It disappears from EmberHost. Its backups are kept. You can also delete its files, which cannot be undone."
      : `It disappears from EmberHost. Its files stay in ${s.dir}, because you added that folder yourself.`,
    confirm: "Remove",
    danger: true,
    checkbox: s.owns_dir ? { label: `Also delete the world and all files in ${s.dir}`, checked: false } : undefined,
  });
  if (!r.ok) return;
  const ok = await attempt("The server was not removed", async () => {
    await api.deleteServer(id, r.checked);
    return true;
  });
  if (ok) {
    toast("success", `${s.name} removed`);
    const { route } = useApp.getState();
    if (route.page === "server" && route.id === id) {
      useApp.setState({ dirty: null });
      void navigate({ page: "overview" });
    }
  }
}

export async function dismissCrash(id: string) {
  await attempt("The notice could not be dismissed", () => api.dismissCrash(id));
}

export const openCrash = (id: string) => openServer(id, "crash");

export async function copyText(text: string, what = "Copied") {
  try {
    await navigator.clipboard.writeText(text);
    toast("success", what, text.length < 80 ? text : undefined);
  } catch {
    toast("error", "Could not copy", "The clipboard is not available.");
  }
}

export async function savePrefs(change: Partial<Preferences>) {
  const { prefs } = useApp.getState();
  if (!prefs) return;
  // Applied at once so sliders and switches feel immediate; put back on failure.
  useApp.setState({ prefs: { ...prefs, ...change } });
  try {
    useApp.setState({ prefs: await api.setPreferences({ ...prefs, ...change }) });
    if ("server_dir" in change || "backup_dir" in change || "memory_budget_mb" in change) useApp.setState({ info: await api.info() });
  } catch (e) {
    useApp.setState({ prefs });
    toast("error", "The setting was not saved", toError(e).message);
  }
}

export const canStart = (id: string) => {
  const s = getServer(id);
  return !!s && isIdle(s.status) && !!s.launch && !s.busy;
};
export const anyLive = () => useApp.getState().servers.some((s) => isLive(s.status));
