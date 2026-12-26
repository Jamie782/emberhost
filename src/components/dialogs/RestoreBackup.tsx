import { useQuery } from "@tanstack/react-query";
import { Button, Empty, ErrorNote, Modal, Skeletons } from "@/components/ui";
import { restoreAsNew, restoreBackup } from "@/components/server/backupActions";
import { api } from "@/services/api";
import { openDialog, useApp } from "@/stores/app";
import { bytes, dateTime } from "@/utils/format";

export function RestoreBackup() {
  const q = useQuery({ queryKey: ["backups", null], queryFn: () => api.backups(null) });
  const servers = useApp((s) => s.servers);
  const close = () => openDialog(null);
  return (
    <Modal title="Restore from backup" onClose={close} width={660}>
      {q.isPending && <Skeletons rows={3} />}
      {q.error && <ErrorNote error={q.error} retry={() => void q.refetch()} />}
      {q.data?.length === 0 && <Empty title="No backups yet" body="Backups you make of any server appear here. To use a ZIP from somewhere else, choose Import from ZIP." />}
      <div className="stack">
        {q.data?.map((b) => (
          <div key={b.id} className="row">
            <div className="min-w-0 flex-1">
              <div className="truncate font-[600]">{b.server_name}</div>
              <div className="truncate text-[13.5px] text-fg2">
                {dateTime(b.created_at)} · {b.software} {b.version} · {bytes(b.size)}
                {b.world_only && " · World only"}
              </div>
            </div>
            {b.missing ? (
              <span className="text-[13.5px] text-error">File missing</span>
            ) : (
              <>
                {!b.world_only && (
                  <Button small onClick={() => (close(), void restoreAsNew(b))}>
                    As new server
                  </Button>
                )}
                <Button small variant="primary" disabled={!servers.some((s) => s.id === b.server_id)} onClick={() => (close(), void restoreBackup(b))}>
                  Restore
                </Button>
              </>
            )}
          </div>
        ))}
      </div>
    </Modal>
  );
}
