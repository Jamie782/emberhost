import { Copy, Ellipsis, RotateCw } from "lucide-react";
import { Suspense, useEffect, useLayoutEffect, useRef, useState } from "react";
import { PrimaryAction } from "@/components/overview/ServerCard";
import { serverMenu } from "@/components/server/menu";
import { Button, Empty, IconButton, Skeletons, StatusBadge } from "@/components/ui";
import { Slides } from "@/components/ui/Slides";
import { Logo } from "@/components/ui/Logo";
import { copyText, restartServers } from "@/services/actions";
import { api } from "@/services/api";
import { navigate, openDialog, openMenu, openServer, useServer } from "@/stores/app";
import type { Server, Tab } from "@/types";
import { contentLabel, softwareName } from "@/utils/format";
import { joinAddress } from "@/utils/network";
import { preloadable, preloadIdle } from "@/utils/preloadable";
import { Dashboard } from "./Dashboard";

const ConsolePage = preloadable(() => import("@/pages/Console/ConsolePage"));
const PlayersPage = preloadable(() => import("@/pages/Players/PlayersPage"));
const FilesPage = preloadable(() => import("@/pages/Files/FilesPage"));
const WorldsPage = preloadable(() => import("@/pages/Worlds/WorldsPage"));
const ModsPage = preloadable(() => import("@/pages/Mods/ModsPage"));
const BackupsPage = preloadable(() => import("@/pages/Backups/BackupsPage"));
const NetworkPage = preloadable(() => import("@/pages/Network/NetworkPage"));
const ServerSettings = preloadable(() => import("./ServerSettings"));
const CrashPage = preloadable(() => import("./CrashPage"));

const PAGES = [ConsolePage, PlayersPage, FilesPage, WorldsPage, ModsPage, BackupsPage, NetworkPage, ServerSettings, CrashPage];

export function tabsFor(s: Server): { id: Tab; label: string }[] {
  const proxy = s.software === "velocity";
  const content = contentLabel(s.software);
  return [
    { id: "dashboard", label: "Dashboard" },
    { id: "console", label: "Console" },
    ...(proxy ? [] : [{ id: "players" as const, label: "Players" }]),
    { id: "files", label: "Files" },
    ...(proxy ? [] : [{ id: "worlds" as const, label: "Worlds" }]),
    ...(content ? [{ id: "content" as const, label: content }] : []),
    { id: "backups", label: "Backups" },
    { id: "network", label: "Network" },
    { id: "settings", label: "Settings" },
  ];
}

export default function ServerPage({ id, tab, path }: { id: string; tab: Tab; path?: string }) {
  const s = useServer(id);
  const tabs = useRef<HTMLDivElement>(null);
  const page = useRef<HTMLDivElement>(null);
  const [cut, setCut] = useState(false);
  useEffect(() => preloadIdle(PAGES), []);
  // New content enters from the side its tab is on.
  const at = s ? tabsFor(s).findIndex((t) => t.id === tab) : 0;
  const [move, setMove] = useState({ at, dir: 1 });
  if (move.at !== at) setMove({ at, dir: at < move.at ? -1 : 1 });
  useLayoutEffect(() => {
    if (page.current) page.current.scrollTop = 0;
  }, [tab]);
  // Narrow windows scroll the tabs; the fade shows that there are more.
  const measure = () => {
    const t = tabs.current;
    if (t) setCut(t.scrollLeft + t.clientWidth < t.scrollWidth - 2);
  };
  useEffect(() => {
    tabs.current?.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: "nearest", inline: "center", behavior: document.documentElement.dataset.motion === "reduced" ? "auto" : "smooth" });
    measure();
    window.addEventListener("resize", measure);
    return () => window.removeEventListener("resize", measure);
  }, [tab]);
  if (!s)
    return (
      <div className="page">
        <Empty title="This server no longer exists">
          <Button onClick={() => void navigate({ page: "overview" })}>Go to Overview</Button>
        </Empty>
      </div>
    );
  // These fill the panel and scroll inside; the others scroll as a page.
  const fills = tab === "console" || tab === "files";
  return (
    <div ref={page} className={`page ${fills ? "flex flex-col !overflow-hidden" : ""}`}>
      <Header s={s} />
      <div ref={tabs} className={`tab-strip mb-[22px] flex-none ${cut ? "cut" : ""}`} onScroll={measure} onWheel={(e) => (e.currentTarget.scrollLeft += e.deltaY)}>
        <Slides className="w-max">
          <div className="tabs" role="tablist" aria-label="Server sections">
            {tabsFor(s).map((t) => (
              <button key={t.id} type="button" role="tab" aria-selected={t.id === tab} onClick={() => t.id !== tab && void openServer(id, t.id)}>
                {t.label}
              </button>
            ))}
          </div>
        </Slides>
      </div>
      <div key={`${id}-${tab}`} className={`tab-in ${fills ? "flex min-h-0 flex-1 flex-col" : ""}`} style={{ "--dir": move.dir } as React.CSSProperties}>
        <Suspense fallback={<Skeletons rows={5} />}>
          {!s.launch && tab !== "files" && tab !== "settings" ? (
            <Empty
              title={s.status === "failed" ? "This server is not installed yet" : "Installing…"}
              body={s.status === "failed" ? "The installation stopped before it finished. You can pick up where it left off." : undefined}
            >
              <Button variant="primary" onClick={() => openDialog({ kind: "progress", id })}>
                {s.status === "failed" ? "Finish setup" : "View progress"}
              </Button>
            </Empty>
          ) : (
            <TabBody s={s} tab={tab} path={path} />
          )}
        </Suspense>
      </div>
    </div>
  );
}

function TabBody({ s, tab, path }: { s: Server; tab: Tab; path?: string }) {
  switch (tab) {
    case "dashboard":
      return <Dashboard s={s} />;
    case "console":
      return <ConsolePage s={s} />;
    case "players":
      return <PlayersPage s={s} />;
    case "files":
      return <FilesPage s={s} open={path} />;
    case "worlds":
      return <WorldsPage s={s} />;
    case "content":
      return <ModsPage s={s} />;
    case "backups":
      return <BackupsPage s={s} />;
    case "network":
      return <NetworkPage s={s} />;
    case "settings":
      return <ServerSettings s={s} />;
    case "crash":
      return <CrashPage s={s} />;
  }
}

function Header({ s }: { s: Server }) {
  const copyAddress = async () => {
    const n = await api.network(s.id).catch(() => null);
    const a = n && joinAddress(n);
    void copyText(a?.address ?? `localhost:${s.port}`, a?.note ?? "Address for this computer copied");
  };
  return (
    <header className="mb-[24px] flex flex-none items-start gap-[17px]">
      <div className="grid h-[58px] w-[58px] flex-none place-items-center overflow-hidden rounded-[17px] border border-soft bg-card">
        {s.icon ? <img src={s.icon} alt="" className="h-full w-full [image-rendering:pixelated]" /> : <Logo size={32} />}
      </div>
      <div className="min-w-0 flex-1">
        <div className="flex items-center gap-[12px]">
          <h1 className="truncate text-[29px] leading-[1.2] font-[680] tracking-[-0.03em]">{s.name}</h1>
          <StatusBadge status={s.status} />
        </div>
        <p className="mt-[2px] truncate text-[15.5px] text-fg2">
          {softwareName[s.software]} · {s.version}
          {s.build && ` · ${s.build}`}
          {s.description && ` · ${s.description}`}
        </p>
      </div>
      <div className="flex flex-none items-center gap-[8px] pt-[11px]">
        <IconButton label="Copy join address" onClick={() => void copyAddress()}>
          <Copy size={17} />
        </IconButton>
        <IconButton label="Restart" disabled={s.status !== "running"} onClick={() => void restartServers([s.id])}>
          <RotateCw size={17} />
        </IconButton>
        <PrimaryAction s={s} className="min-w-[108px]" />
        <IconButton
          label="More actions"
          aria-haspopup="menu"
          onClick={(e) => {
            const r = e.currentTarget.getBoundingClientRect();
            openMenu(r.right - 210, r.bottom + 6, serverMenu(s));
          }}
        >
          <Ellipsis size={19} />
        </IconButton>
      </div>
    </header>
  );
}
