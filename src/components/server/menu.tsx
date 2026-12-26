import { Archive, Copy, FolderOpen, Pencil, Play, RotateCw, Square, SquareTerminal, Trash2, Zap } from "lucide-react";
import { api } from "@/services/api";
import { attempt, backupServers, killServer, removeServer, renameServer, restartServers, startServer, stopServer } from "@/services/actions";
import { openDialog, openServer, type MenuItem } from "@/stores/app";
import type { Server } from "@/types";
import { isIdle, isLive } from "@/utils/format";

const S = 16;

/** The same actions wherever a server can be right-clicked. */
export function serverMenu(s: Server): MenuItem[] {
  const idle = isIdle(s.status);
  const usable = !!s.launch && !s.busy;
  return [
    { label: "Start", icon: <Play size={S} />, disabled: !idle || !usable, onClick: () => void startServer(s.id) },
    { label: "Stop", icon: <Square size={S} />, disabled: !["running", "starting"].includes(s.status), onClick: () => void stopServer(s.id) },
    { label: "Restart", icon: <RotateCw size={S} />, disabled: s.status !== "running", onClick: () => void restartServers([s.id]) },
    ...(isLive(s.status) || s.orphaned ? [{ label: "End process…", icon: <Zap size={S} />, onClick: () => void killServer(s.id) }] : []),
    { label: "", separator: true },
    { label: "Open console", icon: <SquareTerminal size={S} />, onClick: () => void openServer(s.id, "console") },
    { label: "Open folder", icon: <FolderOpen size={S} />, disabled: s.missing, onClick: () => void attempt("The folder could not be opened", () => api.reveal(s.id)) },
    { label: "", separator: true },
    { label: "Rename…", icon: <Pencil size={S} />, onClick: () => void renameServer(s.id) },
    { label: "Duplicate…", icon: <Copy size={S} />, disabled: !idle || !usable, onClick: () => openDialog({ kind: "duplicate", id: s.id }) },
    { label: "Create backup", icon: <Archive size={S} />, disabled: !usable || !(idle || s.status === "running"), onClick: () => void backupServers([s.id]) },
    { label: "", separator: true },
    { label: "Delete…", icon: <Trash2 size={S} />, danger: true, disabled: !idle || s.busy, onClick: () => void removeServer(s.id) },
  ];
}
