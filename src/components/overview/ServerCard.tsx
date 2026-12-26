import { Play, Square } from "lucide-react";
import { serverMenu } from "@/components/server/menu";
import { Button, Progress, StatusBadge, StatusDot } from "@/components/ui";
import { openCrash, startServer, stopServer } from "@/services/actions";
import { openDialog, openMenu, openServer, useApp } from "@/stores/app";
import type { Server } from "@/types";
import { isIdle, memory, softwareName } from "@/utils/format";

export function ServerCard({ s, radius }: { s: Server; radius: string }) {
  const picked = useApp((st) => st.selected.includes(s.id));
  const backup = useApp((st) => st.backupProgress[s.id]);
  const bad = s.status === "crashed" || (s.status === "failed" && !!s.launch);
  const toggle = () => useApp.setState((st) => ({ selected: picked ? st.selected.filter((x) => x !== s.id) : [...st.selected, s.id] }));
  return (
    <article
      className={`card server-card ${picked ? "picked" : ""}`}
      style={{ borderRadius: radius }}
      aria-label={s.name}
      onContextMenu={(e) => {
        e.preventDefault();
        openMenu(e.clientX, e.clientY, serverMenu(s));
      }}
    >
      <div className="flex items-center gap-[13px]">
        <input type="checkbox" className="check" checked={picked} onChange={toggle} aria-label={`Select ${s.name}`} />
        <StatusDot status={s.status} />
        <h3 className="min-w-0 flex-1 truncate text-[19.5px] font-[680]" title={s.name}>
          {s.name}
        </h3>
        <StatusBadge status={s.status} />
      </div>
      <p className="mt-[4px] truncate text-[15px] tracking-[-0.008em] text-fg2">
        {softwareName[s.software]} · {s.version} · {memory(s.max_ram_mb)}
        {s.status === "running" && s.players > 0 && ` · ${s.players} online`}
      </p>
      <div className="mt-auto">{backup !== undefined && <Progress value={backup} label="Backup progress" />}</div>
      <div className="mt-3 flex gap-[10px]">
        <PrimaryAction s={s} />
        {bad ? (
          <Button className="flex-1" onClick={() => void openCrash(s.id)}>
            See why
          </Button>
        ) : (
          <Button className="flex-1" onClick={() => void openServer(s.id)}>
            Open
          </Button>
        )}
      </div>
    </article>
  );
}

export function PrimaryAction({ s, className = "flex-1" }: { s: Server; className?: string }) {
  if (s.status === "installing" || s.status === "updating" || (s.status === "failed" && !s.launch))
    return (
      <Button className={className} onClick={() => openDialog({ kind: "progress", id: s.id })}>
        {s.status === "failed" ? "Finish setup" : "View progress"}
      </Button>
    );
  if (isIdle(s.status))
    return (
      <Button variant="primary" className={className} disabled={!s.launch || s.busy} icon={<Play size={16} strokeWidth={2.1} />} onClick={() => void startServer(s.id)}>
        Start
      </Button>
    );
  const canStop = s.status === "running" || s.status === "starting";
  return (
    <Button className={className} disabled={!canStop} icon={<Square size={14} strokeWidth={2.3} />} onClick={() => void stopServer(s.id)}>
      {canStop ? "Stop" : s.status === "restarting" ? "Restarting" : "Stopping"}
    </Button>
  );
}
