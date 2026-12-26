import { useState } from "react";
import { Button, Modal } from "@/components/ui";
import { api } from "@/services/api";
import { attempt, startServer } from "@/services/actions";
import { native } from "@/services/native";
import { openDialog, useServer } from "@/stores/app";

export const EULA_URL = "https://aka.ms/MinecraftEULA";

export function EulaCheck({ checked, onChange }: { checked: boolean; onChange: (v: boolean) => void }) {
  return (
    <div className="flex items-start gap-3">
      <input id="eula" type="checkbox" className="check" checked={checked} onChange={(e) => onChange(e.target.checked)} />
      <p className="pt-[1px]">
        <label htmlFor="eula">I have read and accept the </label>
        <button type="button" className="link" onClick={() => void native.openExternal(EULA_URL)}>
          Minecraft End User License Agreement
        </button>
        .
      </p>
    </div>
  );
}

export function Eula({ id }: { id: string }) {
  const s = useServer(id);
  const [ok, setOk] = useState(false);
  const close = () => openDialog(null);
  return (
    <Modal
      title="Accept the Minecraft EULA"
      onClose={close}
      width={470}
      footer={
        <>
          <Button onClick={close}>Cancel</Button>
          <Button
            variant="primary"
            disabled={!ok}
            onClick={() =>
              void attempt("The agreement was not saved", async () => {
                await api.acceptEula(id);
                close();
                await startServer(id);
              })
            }
          >
            Accept and start
          </Button>
        </>
      }
    >
      <p className="mb-4 text-fg2">Mojang requires you to accept its agreement before {s?.name ?? "this server"} can run.</p>
      <EulaCheck checked={ok} onChange={setOk} />
    </Modal>
  );
}
