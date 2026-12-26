import { Box, ChevronDown, CircleHelp, Copy, FileArchive, Flag, FolderInput, Gauge, History, PanelLeft, Plus, Settings } from "lucide-react";
import type { ReactNode } from "react";
import { serverMenu } from "@/components/server/menu";
import { StatusDot } from "@/components/ui";
import { Slides } from "@/components/ui/Slides";
import { Logo } from "@/components/ui/Logo";
import { savePrefs } from "@/services/actions";
import { isMac, modKey } from "@/services/native";
import { navigate, openDialog, openMenu, openServer, useApp } from "@/stores/app";
import type { Server } from "@/types";
import { softwareName, statusInfo } from "@/utils/format";

function NavItem({ icon, label, active, onClick, collapsed }: { icon: ReactNode; label: string; active?: boolean; onClick: () => void; collapsed: boolean }) {
  return (
    <button type="button" className={`nav-item ${active ? "active" : ""}`} aria-current={active ? "page" : undefined} aria-label={label} title={collapsed ? label : undefined} onClick={onClick}>
      {icon}
      {!collapsed && <span className="truncate">{label}</span>}
    </button>
  );
}

function ServerItem({ s, active, collapsed }: { s: Server; active: boolean; collapsed: boolean }) {
  // Stopped and running are clear from the marker; the rest deserve a word.
  const note = s.status === "running" ? (s.players ? String(s.players) : null) : s.status === "stopped" ? null : statusInfo[s.status].label;
  return (
    <button
      type="button"
      className={`nav-item ${active ? "active" : ""}`}
      aria-current={active ? "page" : undefined}
      aria-label={`${s.name}, ${statusInfo[s.status].label}`}
      title={collapsed ? `${s.name} (${statusInfo[s.status].label})` : undefined}
      onClick={() => void openServer(s.id)}
      onContextMenu={(e) => {
        e.preventDefault();
        openMenu(e.clientX, e.clientY, serverMenu(s));
      }}
    >
      <span className="grid w-[22px] flex-none place-items-center">
        <StatusDot status={s.status} />
      </span>
      {!collapsed && (
        <>
          <span className="flex min-w-0 flex-1 flex-col leading-[1.18]">
            <span className="truncate text-[16.5px] font-[640] text-fg">{s.name}</span>
            <span className="truncate text-[14px] font-[450] text-fg2">
              {softwareName[s.software]} · {s.version}
            </span>
          </span>
          {note && (
            <span className="flex-none text-[14px] font-[620]" style={{ color: statusInfo[s.status].color }}>
              {note}
            </span>
          )}
        </>
      )}
    </button>
  );
}

export function Sidebar({ width, collapsed }: { width: number; collapsed: boolean }) {
  const servers = useApp((s) => s.servers);
  const route = useApp((s) => s.route);
  const newMenu = (e: React.MouseEvent) => {
    const r = e.currentTarget.getBoundingClientRect();
    openMenu(
      r.right - 236,
      r.bottom + 7,
      [
        { label: "Create new server", icon: <Plus size={16} />, onClick: () => openDialog({ kind: "create" }) },
        { label: "Import existing server", icon: <FolderInput size={16} />, onClick: () => openDialog({ kind: "import", zip: false }) },
        { label: "Import from ZIP", icon: <FileArchive size={16} />, onClick: () => openDialog({ kind: "import", zip: true }) },
        { label: "Restore from backup", icon: <History size={16} />, onClick: () => openDialog({ kind: "restore" }) },
        { label: "Duplicate server", icon: <Copy size={16} />, disabled: !servers.length, onClick: () => openDialog({ kind: "duplicate" }) },
      ],
      236,
    );
  };
  const toggle = (
    <button type="button" className="icon-btn" aria-label="Toggle sidebar" title={`Toggle sidebar (${modKey}+B)`} onClick={() => void savePrefs({ sidebar_collapsed: !collapsed })}>
      <PanelLeft size={18} />
    </button>
  );
  return (
    <aside className="panel side-panel" style={{ width }}>
      <nav className="flex h-full flex-col px-[15px] pb-[15px]" aria-label="Main">
        {isMac && <div data-tauri-drag-region className="h-[46px] flex-none" />}
        <div data-tauri-drag-region className={`flex h-[78px] flex-none items-center ${collapsed ? "justify-center" : "pl-[2px]"}`}>
          {!collapsed && (
            <>
              <span className="pointer-events-none flex flex-1 items-center gap-[13px]">
                <Logo size={30} />
                <span className="text-[19px] font-[700] tracking-[-0.02em]">EmberHost</span>
              </span>
            </>
          )}
          {toggle}
        </div>

        {collapsed ? (
          <button type="button" className="btn primary mb-[17px] !h-[46px] flex-none !px-0" aria-label="New server" title={`New server (${modKey}+N)`} onClick={() => openDialog({ kind: "create" })}>
            <Plus size={20} />
          </button>
        ) : (
          <div className="mb-[17px] flex flex-none gap-[3px]">
            <button type="button" className="btn primary !h-[47px] flex-1 !rounded-r-[6px] !text-[16.5px] !gap-[14px]" title={`${modKey}+N`} onClick={() => openDialog({ kind: "create" })}>
              <Plus size={17} strokeWidth={2.2} />
              New server
            </button>
            <button type="button" className="btn primary !h-[47px] w-[50px] !rounded-l-[6px] !px-0" aria-label="More ways to add a server" aria-haspopup="menu" onClick={newMenu}>
              <ChevronDown size={18} />
            </button>
          </div>
        )}

        <Slides className="flex-none">
          <div className="stack">
            <NavItem collapsed={collapsed} icon={<Gauge size={22} strokeWidth={1.9} />} label="Overview" active={route.page === "overview"} onClick={() => void navigate({ page: "overview" })} />
            <NavItem collapsed={collapsed} icon={<Box size={22} strokeWidth={1.9} />} label="Play Minecraft" active={route.page === "play"} onClick={() => void navigate({ page: "play" })} />
          </div>
        </Slides>

        {collapsed ? <div className="h-4 flex-none" /> : <h2 className="flex-none pt-[18px] pr-4 pb-[7px] pl-4 text-[14px] font-[500] !tracking-normal text-fg2">Your servers</h2>}
        <div className="-mx-1 min-h-[54px] flex-1 overflow-y-auto px-1 [scrollbar-width:none]">
          {servers.length ? (
            <Slides>
              <div className="stack">
                {servers.map((s) => (
                  <ServerItem key={s.id} s={s} collapsed={collapsed} active={route.page === "server" && route.id === s.id} />
                ))}
              </div>
            </Slides>
          ) : (
            !collapsed && <p className="px-4 text-[14px] text-fg3">None yet.</p>
          )}
        </div>

        <Slides className="mt-3 flex-none">
          <div className="stack">
            <NavItem
              collapsed={collapsed}
              icon={<CircleHelp size={22} strokeWidth={1.9} />}
              label="Help & tutorials"
              active={route.page === "help" && route.topic !== "report"}
              onClick={() => void navigate({ page: "help" })}
            />
            <NavItem
              collapsed={collapsed}
              icon={<Flag size={22} strokeWidth={1.9} />}
              label="Report an issue"
              active={route.page === "help" && route.topic === "report"}
              onClick={() => void navigate({ page: "help", topic: "report" })}
            />
            <NavItem collapsed={collapsed} icon={<Settings size={22} strokeWidth={1.9} />} label="Settings" active={route.page === "settings"} onClick={() => void navigate({ page: "settings" })} />
          </div>
        </Slides>
      </nav>
    </aside>
  );
}
