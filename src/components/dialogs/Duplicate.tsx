import { useState } from "react";
import { Button, Field, Modal } from "@/components/ui";
import { api } from "@/services/api";
import { attempt } from "@/services/actions";
import { openDialog, openServer, useApp } from "@/stores/app";
import { isIdle } from "@/utils/format";

export function Duplicate({ id: given }: { id?: string }) {
  const all = useApp((s) => s.servers);
  const servers = all.filter((x) => isIdle(x.status) && x.launch && !x.busy);
  const [id, setId] = useState(given ?? servers[0]?.id ?? "");
  const source = servers.find((s) => s.id === id);
  const [name, setName] = useState(source ? `${source.name} copy` : "");
  const [busy, setBusy] = useState(false);
  const close = () => openDialog(null);
  return (
    <Modal
      title="Duplicate server"
      onClose={close}
      locked={busy}
      width={470}
      footer={
        <>
          <Button disabled={busy} onClick={close}>
            Cancel
          </Button>
          <Button
            variant="primary"
            disabled={!source || !name.trim() || busy}
            onClick={async () => {
              setBusy(true);
              const n = await attempt("The server was not duplicated", () => api.duplicate(id, name), "Server duplicated");
              setBusy(false);
              if (n) {
                close();
                void openServer(n);
              }
            }}
          >
            {busy ? "Copying…" : "Duplicate"}
          </Button>
        </>
      }
    >
      {servers.length ? (
        <div className="flex flex-col gap-4">
          <Field label="Server to copy" hint="Only stopped servers can be copied.">
            <select
              className="input"
              value={id}
              disabled={busy}
              onChange={(e) => {
                setId(e.target.value);
                setName(`${servers.find((s) => s.id === e.target.value)?.name} copy`);
              }}
            >
              {servers.map((s) => (
                <option key={s.id} value={s.id}>
                  {s.name}
                </option>
              ))}
            </select>
          </Field>
          <Field label="Name of the copy" hint="The copy includes the world and gets its own free port.">
            <input className="input" value={name} disabled={busy} onChange={(e) => setName(e.target.value)} />
          </Field>
        </div>
      ) : (
        <p className="text-fg2">Stop a server first. Running servers cannot be copied safely.</p>
      )}
    </Modal>
  );
}
