import { useQuery, useQueryClient } from "@tanstack/react-query";
import { ArrowUpCircle, FileInput, Package, RefreshCw, Trash2 } from "lucide-react";
import { useState } from "react";
import { Button, Empty, ErrorNote, IconButton, Segmented, Skeletons, Switch, Tag } from "@/components/ui";
import { api } from "@/services/api";
import { attempt } from "@/services/actions";
import { native } from "@/services/native";
import { ask, toast } from "@/stores/app";
import type { InstalledContent, Server } from "@/types";
import { bytes, contentLabel, isLive, plural } from "@/utils/format";
import { Browse } from "./Browse";

export default function ModsPage({ s }: { s: Server }) {
  const kind = contentLabel(s.software)!.toLowerCase();
  const [view, setView] = useState<"installed" | "browse">("installed");
  const live = isLive(s.status);
  return (
    <div>
      <div className="mb-4 flex items-center gap-4">
        <Segmented
          label="View"
          value={view}
          onChange={setView}
          options={[
            { value: "installed", label: "Installed" },
            { value: "browse", label: "Get more" },
          ]}
        />
        {live && <span className="text-[14px] text-warning">Stop the server to add, remove or change {kind}.</span>}
      </div>
      <div key={view} className="tab-in" style={{ "--dir": view === "browse" ? 1 : -1 } as React.CSSProperties}>
        {view === "installed" ? <Installed s={s} kind={kind} live={live} onBrowse={() => setView("browse")} /> : <Browse s={s} live={live} />}
      </div>
    </div>
  );
}

function Installed({ s, kind, live, onBrowse }: { s: Server; kind: string; live: boolean; onBrowse: () => void }) {
  const qc = useQueryClient();
  const q = useQuery({ queryKey: ["content", s.id], queryFn: () => api.content(s.id), staleTime: 0 });
  const updates = useQuery({ queryKey: ["content-updates", s.id], queryFn: () => api.updates(s.id), enabled: false });
  const [busy, setBusy] = useState(false);
  const run = async (what: string, f: () => Promise<unknown>, done?: string) => {
    setBusy(true);
    await attempt(what, f, done);
    setBusy(false);
    void qc.invalidateQueries({ queryKey: ["content", s.id] });
  };
  const add = async () => {
    const p = await native.pickFiles("Choose JAR files", ["jar"]);
    if (!p?.length) return;
    const r = await ask({
      title: `Add ${plural(p.length, "file")}?`,
      body: "Mods and plugins are programs with full access to your files, and EmberHost cannot check who made these. Only add JARs from sources you trust.",
      confirm: "Add",
    });
    if (r.ok) await run("The files were not added", () => api.importContent(s.id, p), `${plural(p.length, "file")} added`);
  };
  const check = async () => {
    const r = await updates.refetch();
    if (r.error) return;
    if (!r.data?.length) toast("success", "Everything on Modrinth is up to date");
  };
  const updateFor = (c: InstalledContent) => updates.data?.find((u) => u.file === c.file);
  const update = (list: InstalledContent[]) =>
    run(
      "The update did not finish",
      async () => {
        await api.install(
          s.id,
          list.map((c) => {
            const u = updateFor(c)!;
            return { provider: "modrinth" as const, project: u.project, title: c.name, icon: c.origin?.icon ?? null, release: u.release, replaces: c.file };
          }),
        );
        await updates.refetch();
      },
      list.length === 1 ? `${list[0].name} updated` : `${list.length} updated`,
    );
  if (q.isPending) return <Skeletons />;
  if (q.error) return <ErrorNote error={q.error} retry={() => void q.refetch()} />;
  const outdated = q.data.filter(updateFor);
  return (
    <div>
      <div className="mb-3 flex items-center gap-[10px]">
        <p className="flex-1 text-fg2">{q.data.length ? `${q.data.length} installed` : ""}</p>
        {outdated.length > 1 && (
          <Button variant="primary" disabled={live || busy} onClick={() => void update(outdated)}>
            Update all {outdated.length}
          </Button>
        )}
        {q.data.length > 0 && (
          <Button icon={<RefreshCw size={15} className={updates.isFetching ? "animate-spin" : ""} />} disabled={updates.isFetching} title="Looks files up on Modrinth by their fingerprint" onClick={() => void check()}>
            Check for updates
          </Button>
        )}
        <Button icon={<FileInput size={16} />} disabled={live || busy} onClick={() => void add()}>
          Add JAR
        </Button>
      </div>
      {updates.error && (
        <div className="mb-3">
          <ErrorNote error={updates.error} />
        </div>
      )}
      {!q.data.length && (
        <Empty icon={<Package size={32} />} title={`No ${kind} yet`} body={`Find ${kind} made for ${s.version}, or add a JAR you already have.`}>
          <Button variant="primary" onClick={onBrowse}>
            Browse {kind}
          </Button>
        </Empty>
      )}
      <div className="stack">
        {q.data.map((c) => {
          const u = updateFor(c);
          return (
            <div key={c.file} className="row !min-h-[68px]">
              <Icon src={c.origin?.icon ?? null} />
              <div className={`min-w-0 flex-1 ${c.enabled ? "" : "opacity-50"}`}>
                <div className="flex items-center gap-[9px]">
                  <span className="truncate text-[16px] font-[620]">{c.name}</span>
                  {c.version && <span className="truncate text-[13.5px] text-fg3">{c.version}</span>}
                  {!c.recognised && <Tag color="var(--warning)">Unknown JAR</Tag>}
                </div>
                <div className="truncate text-[13.5px] text-fg2">{c.description ?? c.file}</div>
              </div>
              <span className="tnum text-[13.5px] text-fg3">{bytes(c.size)}</span>
              {u && (
                <Button small icon={<ArrowUpCircle size={15} />} disabled={live || busy} title={`Update to ${u.release.version}`} onClick={() => void update([c])}>
                  Update
                </Button>
              )}
              <Switch label={`${c.name} on`} checked={c.enabled} disabled={live || busy} onChange={(v) => void run("It was not changed", () => api.toggleContent(s.id, c.file, v))} />
              <IconButton
                label="Uninstall"
                disabled={live || busy}
                onClick={async () => {
                  const r = await ask({ title: `Uninstall ${c.name}?`, body: "The file is deleted. Its settings stay in the server's folder.", confirm: "Uninstall", danger: true });
                  if (r.ok) await run("It was not uninstalled", () => api.uninstall(s.id, c.file), `${c.name} uninstalled`);
                }}
              >
                <Trash2 size={17} />
              </IconButton>
            </div>
          );
        })}
      </div>
    </div>
  );
}

export function Icon({ src, size = 42 }: { src: string | null; size?: number }) {
  const [bad, setBad] = useState(false);
  return (
    <span className="grid flex-none place-items-center overflow-hidden rounded-[11px] bg-button text-fg3" style={{ width: size, height: size }}>
      {src && !bad ? <img src={src} alt="" loading="lazy" className="h-full w-full object-cover" onError={() => setBad(true)} /> : <Package size={size / 2.1} />}
    </span>
  );
}
