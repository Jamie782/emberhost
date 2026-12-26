import { api } from "@/services/api";
import { attempt } from "@/services/actions";
import { ask, getServer, openServer, toast } from "@/stores/app";
import type { Backup } from "@/types";
import { dateTime, isIdle } from "@/utils/format";

export async function restoreBackup(b: Backup) {
  const s = getServer(b.server_id);
  if (!s) return;
  if (!isIdle(s.status)) return toast("error", "Stop the server first", "Files cannot be replaced while the server uses them.");
  const r = await ask({
    title: `Restore ${s.name}?`,
    body: `${b.world_only ? "The world" : "All files"} will go back to ${dateTime(b.created_at)}. EmberHost first backs up how things are now, so you can undo this.`,
    confirm: "Restore",
    danger: true,
  });
  if (r.ok) await attempt("The backup was not restored", () => api.restoreBackup(b.id), `${s.name} restored`);
}

export async function restoreAsNew(b: Backup) {
  const r = await ask({ title: "Restore as a new server", body: "Your current servers stay as they are.", confirm: "Create server", input: { label: "Name", value: `${b.server_name} restored` } });
  if (!r.ok) return;
  const id = await attempt("The server was not created", () => api.restoreAsNew(b.id, r.text), "Server restored");
  if (id) void openServer(id);
}
