import { FileArchive, FolderOpen } from "lucide-react";
import { useState } from "react";
import { Button, ErrorNote, Field, Modal, Segmented } from "@/components/ui";
import { MemorySlider } from "@/components/server/MemorySlider";
import { api } from "@/services/api";
import { attempt } from "@/services/actions";
import { native } from "@/services/native";
import { openDialog, openServer, useApp } from "@/stores/app";
import type { Detected } from "@/types";
import { softwareName } from "@/utils/format";

export function ImportServer({ zip }: { zip: boolean }) {
  const [path, setPath] = useState("");
  const [name, setName] = useState("");
  const [mode, setMode] = useState<"copy" | "place">("copy");
  const [ram, setRam] = useState(useApp.getState().prefs?.default_max_ram_mb ?? 3072);
  const [found, setFound] = useState<Detected | null>(null);
  const [error, setError] = useState<unknown>(null);
  const [busy, setBusy] = useState(false);
  const close = () => openDialog(null);

  const choose = async () => {
    const p = zip ? await native.pickFile("Choose a server ZIP", ["zip"]) : await native.pickFolder("Choose a server folder");
    if (!p) return;
    setPath(p);
    setName((n) => n || (p.split(/[\\/]/).pop() ?? "").replace(/\.zip$/i, ""));
    setError(null);
    setFound(null);
    if (!zip)
      try {
        setFound(await api.inspectImport(p));
      } catch (e) {
        setError(e);
      }
  };
  const ready = path && name.trim() && !error && (zip || found);
  return (
    <Modal
      title={zip ? "Import from ZIP" : "Import existing server"}
      onClose={close}
      locked={busy}
      footer={
        <>
          <Button disabled={busy} onClick={close}>
            Cancel
          </Button>
          <Button
            variant="primary"
            disabled={!ready || busy}
            onClick={async () => {
              setBusy(true);
              const id = await attempt("The server was not imported", () => api.importServer({ path, name, in_place: !zip && mode === "place", max_ram_mb: ram }), "Server imported");
              setBusy(false);
              if (id) {
                close();
                void openServer(id);
              }
            }}
          >
            {busy ? "Importing…" : "Import"}
          </Button>
        </>
      }
    >
      <div className="flex flex-col gap-5">
        <button type="button" className="card solo flex items-center gap-4 px-5 py-4 text-left hover:border-line" disabled={busy} onClick={() => void choose()}>
          {zip ? <FileArchive size={24} className="flex-none text-fg2" /> : <FolderOpen size={24} className="flex-none text-fg2" />}
          <span className="min-w-0 flex-1">
            <span className="block font-[600]">{path ? "Chosen" : zip ? "Choose a ZIP file" : "Choose the server's folder"}</span>
            <span className="block truncate text-[13.5px] text-fg2" title={path}>
              {path || (zip ? "It should contain the server JAR and its world." : "The folder that contains the server JAR.")}
            </span>
          </span>
        </button>
        {error != null && <ErrorNote error={error} />}
        {found && (
          <p className="text-fg2">
            Found <strong className="font-[600] text-fg">{softwareName[found.software]}</strong>
            {found.version && ` for Minecraft ${found.version}`}, port {found.port}.
          </p>
        )}
        <Field label="Name">
          <input className="input" value={name} disabled={busy} maxLength={60} onChange={(e) => setName(e.target.value)} />
        </Field>
        {!zip && (
          <div>
            <Segmented
              label="What to do with the files"
              value={mode}
              onChange={setMode}
              options={[
                { value: "copy", label: "Copy into EmberHost" },
                { value: "place", label: "Use where it is" },
              ]}
            />
            <p className="mt-2 text-[13.5px] text-fg3">{mode === "copy" ? "The original folder is left untouched." : "EmberHost will manage the original folder and never delete it."}</p>
          </div>
        )}
        <MemorySlider value={ram} onChange={setRam} />
      </div>
    </Modal>
  );
}
