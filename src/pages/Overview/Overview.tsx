import { Archive, FolderInput, Play, Plus, RotateCw, Square, X } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useEffect, useRef, useState, type ReactNode } from "react";
import { CrashAlert } from "@/components/overview/CrashAlert";
import { ServerCard } from "@/components/overview/ServerCard";
import { Button, Skeletons } from "@/components/ui";
import { Logo } from "@/components/ui/Logo";
import { backupServers, restartServers, startServers, stopServers } from "@/services/actions";
import { openDialog, useApp } from "@/stores/app";
import { isIdle, memory } from "@/utils/format";

function Stat({ label, value, children }: { label: ReactNode; value: ReactNode; children?: ReactNode }) {
  return (
    <div className="card">
      <span className="text-[14.5px] font-[500] tracking-[-0.01em] text-fg2">{label}</span>
      <div className="flex items-center gap-[8px]">
        <span className="tnum text-[31px] leading-[1.25] font-[720] tracking-[-0.03em]">{value}</span>
        {children}
      </div>
    </div>
  );
}

/** Corners at the outside of the grid are large, the rest small. */
function corners(i: number, n: number, cols: number): string {
  const rows = Math.ceil(n / cols);
  const row = Math.floor(i / cols);
  const col = i % cols;
  const lastInRow = col === cols - 1 || i === n - 1;
  const bottom = row === rows - 1 || i + cols >= n;
  const [big, small] = ["28px", "6px"];
  return [row === 0 && col === 0, row === 0 && lastInRow, bottom && lastInRow, row === rows - 1 && col === 0].map((b) => (b ? big : small)).join(" ");
}

function useColumns() {
  const ref = useRef<HTMLDivElement>(null);
  const [cols, setCols] = useState(2);
  useEffect(() => {
    if (!ref.current) return;
    const o = new ResizeObserver(([e]) => setCols(e.contentRect.width > 1500 ? 3 : e.contentRect.width < 660 ? 1 : 2));
    o.observe(ref.current);
    return () => o.disconnect();
  }, []);
  return [ref, cols] as const;
}

export function Overview() {
  const { servers, ready, metrics, info, selected } = useApp();
  const [ref, cols] = useColumns();
  const running = servers.filter((s) => s.status === "running");
  const ids = servers.map((s) => s.id);
  const canStart = servers.some((s) => isIdle(s.status) && s.launch && !s.busy);
  const canStop = servers.some((s) => s.status === "running" || s.status === "starting");
  const usedMb = metrics.memory_used / 1048576;
  const budget = info?.system.budget_mb ?? 0;

  if (ready && !servers.length) return <Welcome />;
  return (
    <div className="page">
      <header className="mb-[28px] flex items-start justify-between gap-6">
        <div>
          <h1 className="text-[39px] leading-[1.12] font-[680] tracking-[-0.034em]">Overview</h1>
          <p className="tnum -mt-[2px] text-[16px] tracking-[-0.01em] text-fg2">
            {running.length} of {servers.length} {servers.length === 1 ? "server" : "servers"} running
          </p>
        </div>
        <div className="flex gap-[10px] pt-[11px]">
          <Button disabled={!canStart} icon={<Play size={16} strokeWidth={2.1} />} onClick={() => void startServers(ids)}>
            Start all
          </Button>
          <Button variant="quiet" disabled={!canStop} icon={<Square size={13} strokeWidth={2.3} />} onClick={() => void stopServers(ids)}>
            Stop all
          </Button>
        </div>
      </header>

      <CrashAlert />

      <section className="stats mb-[29px]" aria-label="Summary">
        <Stat label="Servers" value={servers.length} />
        <Stat label="Running" value={running.length} />
        <Stat label="Players online" value={running.reduce((n, s) => n + s.players, 0)} />
        <Stat label={<span className="whitespace-nowrap">Memory in use</span>} value={usedMb ? memory(usedMb).split(" ")[0] : 0}>
          <span className="flex-none pt-[2px] text-[15.5px] text-fg2" title="Memory your servers use, out of what this computer can safely give them. Change the limit in Settings, Servers.">
            {usedMb > 0 && usedMb < 1024 ? "MB " : ""}of {memory(budget)}
          </span>
          <div className="bar ml-[6px] min-w-0 flex-1" role="progressbar" aria-label="Memory in use" aria-valuenow={Math.round((usedMb / Math.max(1, budget)) * 100)}>
            <i style={{ width: `${Math.min(100, (usedMb / Math.max(1, budget)) * 100)}%` }} />
          </div>
        </Stat>
      </section>

      <section ref={ref} className="servers" style={{ "--cols": cols } as React.CSSProperties} aria-label="Servers">
        {ready ? servers.map((s, i) => <ServerCard key={s.id} s={s} radius={corners(i, servers.length, cols)} />) : <Skeletons rows={2} height={168} />}
      </section>

      <AnimatePresence>
        {selected.length > 0 && (
          <motion.div
            initial={{ opacity: 0, y: 14 }}
            animate={{ opacity: 1, y: 0 }}
            exit={{ opacity: 0, y: 14 }}
            transition={{ duration: 0.18 }}
            className="sticky bottom-0 z-10 mx-auto mt-6 flex w-fit items-center gap-[6px] rounded-full border border-line bg-elevated py-[7px] pr-[8px] pl-5"
            role="toolbar"
            aria-label="Selected servers"
          >
            <span className="tnum mr-2 font-[600]">{selected.length} selected</span>
            <Button small icon={<Play size={14} />} disabled={!servers.some((s) => selected.includes(s.id) && isIdle(s.status))} onClick={() => void startServers(selected)}>
              Start
            </Button>
            <Button small icon={<Square size={12} strokeWidth={2.3} />} disabled={!running.some((s) => selected.includes(s.id))} onClick={() => void stopServers(selected)}>
              Stop
            </Button>
            <Button small icon={<RotateCw size={14} />} disabled={!running.some((s) => selected.includes(s.id))} onClick={() => void restartServers(selected)}>
              Restart
            </Button>
            <Button small icon={<Archive size={14} />} onClick={() => void backupServers(selected)}>
              Back up
            </Button>
            <button type="button" className="icon-btn" aria-label="Clear selection" title="Clear selection" onClick={() => useApp.setState({ selected: [] })}>
              <X size={17} />
            </button>
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
}

function Welcome() {
  return (
    <div className="page grid place-items-center">
      <div className="flex flex-col items-center pb-10 text-center">
        <Logo size={76} />
        <h1 className="mt-7 text-[36px] leading-tight font-[650] tracking-[-0.032em]">Your first server starts here.</h1>
        <p className="mt-2 text-[17px] text-fg2">Create a Minecraft server in just a few steps.</p>
        <div className="mt-8 flex gap-[10px]">
          <Button variant="primary" className="!h-[46px] !px-6" icon={<Plus size={17} />} onClick={() => openDialog({ kind: "create" })}>
            Create your first server
          </Button>
          <Button className="!h-[46px] !px-6" icon={<FolderInput size={17} />} onClick={() => openDialog({ kind: "import", zip: false })}>
            Import server
          </Button>
        </div>
      </div>
    </div>
  );
}
