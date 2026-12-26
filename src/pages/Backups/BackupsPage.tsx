import { useQuery } from "@tanstack/react-query";
import { Archive, ChevronDown, Ellipsis, FolderOpen } from "lucide-react";
import { restoreAsNew, restoreBackup } from "@/components/server/backupActions";
import { PolicyFields } from "@/components/server/PolicyFields";
import { Button, Empty, ErrorNote, IconButton, Progress, SectionTitle, Skeletons, Tag } from "@/components/ui";
import { api } from "@/services/api";
import { attempt, backupServers } from "@/services/actions";
import { native } from "@/services/native";
import { ask, openMenu, useApp, type MenuItem } from "@/stores/app";
import type { Backup, Server } from "@/types";
import { bytes, dateTime, isIdle, plural } from "@/utils/format";

export default function BackupsPage({ s }: { s: Server }) {
  const q = useQuery({ queryKey: ["backups", s.id], queryFn: () => api.backups(s.id) });
  const progress = useApp((st) => st.backupProgress[s.id]);
  const idle = isIdle(s.status) && !s.busy;
  const can = !s.busy && (idle || s.status === "running");
  const total = q.data?.reduce((n, b) => n + b.size, 0) ?? 0;
  const menu = (b: Backup): MenuItem[] => [
    { label: "Restore…", disabled: !idle || b.missing, onClick: () => void restoreBackup(b) },
    { label: "Restore as new server…", disabled: b.world_only || b.missing, onClick: () => void restoreAsNew(b) },
    { label: "", separator: true },
    { label: "Verify", disabled: b.missing, onClick: () => void attempt("This backup is not usable", () => api.verifyBackup(b.id), "The backup is complete and unchanged") },
    {
      label: "Export…",
      disabled: b.missing,
      onClick: async () => {
        const p = await native.saveFile("Export backup", `${b.server_name} ${b.created_at.slice(0, 10)}.zip`);
        if (p) await attempt("The backup was not exported", () => api.exportBackup(b.id, p), "Backup exported");
      },
    },
    { label: "", separator: true },
    {
      label: "Delete…",
      danger: true,
      onClick: async () => {
        const r = await ask({ title: "Delete this backup?", body: `The backup from ${dateTime(b.created_at)} cannot be recovered afterwards.`, confirm: "Delete", danger: true });
        if (r.ok) await attempt("The backup was not deleted", () => api.deleteBackup(b.id));
      },
    },
  ];
  return (
    <div>
      <div className="mb-4 flex items-center gap-[10px]">
        <p className="tnum flex-1 text-fg2">{q.data?.length ? `${plural(q.data.length, "backup")}, ${bytes(total)}` : ""}</p>
        <Button icon={<FolderOpen size={16} />} onClick={() => void attempt("The folder could not be opened", () => api.openBackups(s.id))}>
          Open folder
        </Button>
        <div className="flex gap-[3px]">
          <Button variant="primary" className="!rounded-r-[6px]" disabled={!can} icon={<Archive size={16} />} onClick={() => void backupServers([s.id])}>
            Back up now
          </Button>
          <button
            type="button"
            className="btn primary !w-[38px] !rounded-l-[6px] !px-0"
            aria-label="Backup type"
            aria-haspopup="menu"
            disabled={!can}
            onClick={(e) => {
              const r = e.currentTarget.getBoundingClientRect();
              openMenu(r.right - 210, r.bottom + 6, [
                { label: "Everything", onClick: () => void backupServers([s.id]) },
                { label: "World only", disabled: s.software === "velocity", onClick: () => void backupServers([s.id], true) },
              ]);
            }}
          >
            <ChevronDown size={16} />
          </button>
        </div>
      </div>
      {progress !== undefined && (
        <div className="card solo mb-3 px-[20px] py-4">
          <div className="mb-[9px] flex justify-between">
            <span className="font-[550]">Backing up</span>
            <span className="tnum text-fg2">{Math.round(progress * 100)}%</span>
          </div>
          <Progress label="Backup progress" value={progress} />
        </div>
      )}
      {q.isPending && <Skeletons rows={3} />}
      {q.error && <ErrorNote error={q.error} retry={() => void q.refetch()} />}
      {q.data?.length === 0 && progress === undefined && <Empty title="No backups yet" body="Make one before big changes. It works while people are playing too." />}
      <div className="stack">
        {q.data?.map((b) => (
          <div key={b.id} className="row !min-h-[66px]">
            <div className="min-w-0 flex-1">
              <div className="flex items-center gap-[9px] text-[16px] font-[620]">
                {b.name}
                {b.world_only && <Tag>World only</Tag>}
                {b.missing && <Tag color="var(--error)">File missing</Tag>}
              </div>
              <div className="tnum text-[13.5px] text-fg2">
                {dateTime(b.created_at)} · {b.software} {b.version}
              </div>
            </div>
            <span className="tnum text-[14px] text-fg2">{bytes(b.size)}</span>
            <Button small disabled={!idle || b.missing} title={idle ? undefined : "Stop the server to restore"} onClick={() => void restoreBackup(b)}>
              Restore
            </Button>
            <IconButton label="More" aria-haspopup="menu" onClick={(e) => openMenu(e.currentTarget.getBoundingClientRect().right - 230, e.currentTarget.getBoundingClientRect().bottom + 4, menu(b), 230)}>
              <Ellipsis size={18} />
            </IconButton>
          </div>
        ))}
      </div>
      <SectionTitle>Schedule</SectionTitle>
      <PolicyFields value={s.backup_policy} onChange={(backup_policy) => void attempt("The schedule was not saved", () => api.updateServer(s.id, { backup_policy }))} />
    </div>
  );
}
