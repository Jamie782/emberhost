import { Archive, Box, CircleHelp, FolderInput, Gauge, Play, Plus, RotateCw, Search, Server, Settings, Square, SquareTerminal } from "lucide-react";
import { useMemo, useState, type ReactNode } from "react";
import { backupServers, restartServers, startServer, startServers, stopServer, stopServers } from "@/services/actions";
import { modKey } from "@/services/native";
import { navigate, openDialog, openServer, useApp } from "@/stores/app";
import { isIdle, softwareName } from "@/utils/format";
import { useEffect, useRef } from "react";

interface Item {
  label: string;
  note?: string;
  icon: ReactNode;
  keys?: string;
  run: () => void;
}
const S = 18;

export default function Palette() {
  const servers = useApp((s) => s.servers);
  const [query, setQuery] = useState("");
  const [at, setAt] = useState(0);
  const dialog = useRef<HTMLDialogElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const close = () => useApp.setState({ palette: false });
  useEffect(() => {
    const d = dialog.current!;
    if (!d.open) d.showModal();
    return () => d.close();
  }, []);

  const items = useMemo<Item[]>(() => {
    const ids = servers.map((s) => s.id);
    const all: Item[] = [
      ...servers.map((s) => ({ label: s.name, note: `${softwareName[s.software]} ${s.version}`, icon: <Server size={S} />, run: () => void openServer(s.id) })),
      ...servers.filter((s) => isIdle(s.status) && s.launch).map((s) => ({ label: `Start ${s.name}`, icon: <Play size={S} />, run: () => void startServer(s.id) })),
      ...servers
        .filter((s) => s.status === "running")
        .flatMap((s) => [
          { label: `Stop ${s.name}`, icon: <Square size={S} />, run: () => void stopServer(s.id) },
          { label: `Restart ${s.name}`, icon: <RotateCw size={S} />, run: () => void restartServers([s.id]) },
        ]),
      ...servers.map((s) => ({ label: `Console of ${s.name}`, icon: <SquareTerminal size={S} />, run: () => void openServer(s.id, "console") })),
      ...servers.filter((s) => s.launch).map((s) => ({ label: `Back up ${s.name}`, icon: <Archive size={S} />, run: () => void backupServers([s.id]) })),
      { label: "New server", icon: <Plus size={S} />, keys: `${modKey} N`, run: () => openDialog({ kind: "create" }) },
      { label: "Import server", icon: <FolderInput size={S} />, run: () => openDialog({ kind: "import", zip: false }) },
      { label: "Start all servers", icon: <Play size={S} />, run: () => void startServers(ids) },
      { label: "Stop all servers", icon: <Square size={S} />, run: () => void stopServers(ids) },
      { label: "Overview", icon: <Gauge size={S} />, run: () => void navigate({ page: "overview" }) },
      { label: "Play Minecraft", icon: <Box size={S} />, run: () => void navigate({ page: "play" }) },
      { label: "Settings", icon: <Settings size={S} />, keys: `${modKey} ,`, run: () => void navigate({ page: "settings" }) },
      { label: "Help & tutorials", icon: <CircleHelp size={S} />, run: () => void navigate({ page: "help" }) },
    ];
    const words = query.toLowerCase().split(/\s+/).filter(Boolean);
    return all.filter((i) => words.every((w) => `${i.label} ${i.note ?? ""}`.toLowerCase().includes(w))).slice(0, 40);
  }, [servers, query]);

  const move = (n: number) => {
    setAt(n);
    list.current?.children[n]?.scrollIntoView({ block: "nearest" });
  };
  const run = (i?: Item) => {
    close();
    i?.run();
  };
  return (
    <dialog
      ref={dialog}
      className="modal !mt-[14vh]"
      style={{ width: 580 }}
      aria-label="Command palette"
      onCancel={(e) => (e.preventDefault(), close())}
      onClick={(e) => e.target === dialog.current && close()}
    >
      <div className="flex items-center gap-3 border-b border-soft px-5">
        <Search size={18} className="text-fg3" />
        <input
          autoFocus
          className="bare h-[58px] flex-1 bg-transparent text-[17px] outline-none"
          placeholder="Search servers and actions"
          aria-label="Search servers and actions"
          value={query}
          onChange={(e) => (setQuery(e.target.value), setAt(0))}
          onKeyDown={(e) => {
            if (e.key === "ArrowDown") move(Math.min(items.length - 1, at + 1));
            else if (e.key === "ArrowUp") move(Math.max(0, at - 1));
            else if (e.key === "Enter") run(items[at]);
            else return;
            e.preventDefault();
          }}
        />
        <kbd>Esc</kbd>
      </div>
      <div ref={list} className="max-h-[380px] overflow-y-auto p-2" role="listbox">
        {items.map((i, n) => (
          <button
            key={i.label + n}
            type="button"
            role="option"
            tabIndex={-1}
            aria-selected={n === at}
            className={`flex h-[44px] w-full items-center gap-[14px] rounded-[13px] px-[14px] text-left ${n === at ? "bg-selected" : ""}`}
            onMouseMove={() => n !== at && setAt(n)}
            onClick={() => run(i)}
          >
            <span className="text-fg2">{i.icon}</span>
            <span className="truncate font-[550]">{i.label}</span>
            <span className="flex-1 truncate text-[13.5px] text-fg3">{i.note}</span>
            {i.keys && <kbd>{i.keys}</kbd>}
          </button>
        ))}
        {!items.length && <p className="py-8 text-center text-fg3">Nothing matches “{query}”.</p>}
      </div>
    </dialog>
  );
}
