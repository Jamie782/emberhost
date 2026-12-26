import { useCallback, useState } from "react";
import { Button, Modal } from "@/components/ui";
import { VersionPicker } from "@/components/server/VersionPicker";
import { api } from "@/services/api";
import { attempt } from "@/services/actions";
import { openDialog, useApp, useServer } from "@/stores/app";
import { softwareName } from "@/utils/format";

export function ChangeVersion({ id }: { id: string }) {
  const s = useServer(id);
  const [version, setVersion] = useState(s?.version ?? "");
  const [build, setBuild] = useState<string | null>(null);
  const change = useCallback((v: string, b: string | null) => (setVersion(v), setBuild(b)), []);
  const close = () => openDialog(null);
  if (!s) return null;
  return (
    <Modal
      title={`Change ${softwareName[s.software]} version`}
      onClose={close}
      width={600}
      footer={
        <>
          <Button onClick={close}>Cancel</Button>
          <Button
            variant="primary"
            disabled={!version}
            onClick={() =>
              void attempt("The version was not changed", async () => {
                useApp.setState((st) => ({ progress: Object.fromEntries(Object.entries(st.progress).filter(([k]) => k !== id)) }));
                await api.changeVersion(id, s.software, version, build);
                openDialog({ kind: "progress", id });
              })
            }
          >
            Back up and change
          </Button>
        </>
      }
    >
      <p className="mb-4 text-fg2">
        Now on {s.version}. EmberHost makes a full backup first. Going back to an older version usually breaks the world, so restore that backup instead.
      </p>
      <VersionPicker software={s.software} version={version} build={build} onChange={change} />
    </Modal>
  );
}
