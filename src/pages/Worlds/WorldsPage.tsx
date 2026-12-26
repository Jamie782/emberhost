import { useQuery, useQueryClient } from "@tanstack/react-query";
import { Ellipsis, FileArchive, FolderInput, Globe, Plus } from "lucide-react";
import { useState } from "react";
import { Button, ErrorNote, Field, IconButton, Modal, Skeletons, Tag } from "@/components/ui";
import { api } from "@/services/api";
import { attempt } from "@/services/actions";
import { native } from "@/services/native";
import { ask, openMenu, type MenuItem } from "@/stores/app";
import type { Server, World } from "@/types";
import { isLive, bytes, dateTime, isIdle } from "@/utils/format";

export default function WorldsPage({ s }: { s: Server }) {
  const qc = useQueryClient();
  const q = useQuery({ queryKey: ["worlds", s.id], queryFn: () => api.worlds(s.id), staleTime: 0 });
  const [creating, setCreating] = useState(false);
  const idle = isIdle(s.status) && !s.busy;
  const run = async (what: string, f: () => Promise<unknown>, done?: string) => {
    await attempt(what, f, done);
    void qc.invalidateQueries({ queryKey: ["worlds", s.id] });
  };
  const importFrom = async (zip: boolean) => {
    const p = zip ? await native.pickFile("Choose a world ZIP", ["zip"]) : await native.pickFolder("Choose a world folder");
    if (!p) return;
    const r = await ask({ title: "Import world", body: "It is copied in. You can switch to it afterwards.", confirm: "Import", input: { label: "World name", value: (p.split(/[\\/]/).pop() ?? "world").replace(/\.zip$/i, "") } });
    if (r.ok) await run("The world was not imported", () => api.importWorld(s.id, p, r.text), "World imported");
  };
  const menu = (w: World): MenuItem[] => [
    { label: "Use this world", disabled: w.active, onClick: () => void run("The world was not switched", () => api.activateWorld(s.id, w.name), `${w.name} is used from the next start`) },
    {
      label: "Rename…",
      onClick: async () => {
        const r = await ask({ title: "Rename world", body: "", confirm: "Rename", input: { label: "Name", value: w.name } });
        if (r.ok && r.text !== w.name) await run("The world was not renamed", () => api.renameWorld(s.id, w.name, r.text));
      },
    },
    {
      label: "Export as ZIP…",
      onClick: async () => {
        const p = await native.saveFile("Export world", `${w.name}.zip`);
        if (p) await run("The world was not exported", () => api.exportWorld(s.id, w.name, p), "World exported");
      },
    },
    { label: "", separator: true },
    {
      label: "Reset world…",
      danger: true,
      onClick: async () => {
        const r = await ask({
          title: `Reset ${w.name}?`,
          body: "Everything built in this world is replaced by a newly generated one. EmberHost makes a full backup first.",
          confirm: "Back up and reset",
          danger: true,
          input: { label: "Type the world's name to confirm", value: "", placeholder: w.name },
        });
        if (!r.ok) return;
        if (r.text !== w.name) return void ask({ title: "The name does not match", body: "Nothing was changed.", confirm: "OK" });
        const seed = await ask({ title: "Choose a seed", body: "Use the word random for a new random world.", confirm: "Reset world", danger: true, input: { label: "Seed", value: "random" } });
        if (seed.ok) await run("The world was not reset", () => api.resetWorld(s.id, w.name, seed.text === "random" ? "" : seed.text), "The world was reset. It is generated on the next start.");
      },
    },
    {
      label: "Delete world…",
      danger: true,
      disabled: w.active,
      onClick: async () => {
        const r = await ask({ title: `Delete ${w.name}?`, body: "EmberHost makes a full backup first, so you can get it back from Backups.", confirm: "Back up and delete", danger: true });
        if (r.ok) await run("The world was not deleted", () => api.deleteWorld(s.id, w.name), "World deleted");
      },
    },
  ];
  return (
    <div>
      <div className="mb-4 flex items-center gap-[10px]">
        <p className="flex-1 text-fg2">{idle ? "One world is used at a time." : s.busy ? "Working…" : "Stop the server to change its worlds."}</p>
        <Button
          disabled={!idle}
          icon={<FolderInput size={16} />}
          onClick={(e) => {
            const r = e.currentTarget.getBoundingClientRect();
            openMenu(r.left, r.bottom + 6, [
              { label: "From a folder", icon: <FolderInput size={16} />, onClick: () => void importFrom(false) },
              { label: "From a ZIP", icon: <FileArchive size={16} />, onClick: () => void importFrom(true) },
            ]);
          }}
        >
          Import
        </Button>
        <Button variant="primary" disabled={!idle} icon={<Plus size={16} />} onClick={() => setCreating(true)}>
          New world
        </Button>
      </div>
      {q.isPending && <Skeletons rows={2} />}
      {q.error && <ErrorNote error={q.error} retry={() => void q.refetch()} />}
      <div className="stack">
        {q.data?.map((w) => (
          <div key={w.name} className="row !min-h-[70px]">
            <Globe size={22} className="flex-none text-fg2" />
            <div className="min-w-0 flex-1">
              <div className="flex items-center gap-[9px] text-[16px] font-[620]">
                <span className="truncate">{w.name}</span>
                {w.active && <Tag color="var(--success)">In use</Tag>}
              </div>
              <div className="text-[13.5px] text-fg2">
                {w.pending ? (isLive(s.status) ? "New, and not saved to disk yet" : "Generated the next time the server starts") : `${bytes(w.size)}${w.modified ? ` · saved ${dateTime(w.modified)}` : ""}`}
                {w.companions.length > 0 && " · includes the Nether and End"}
              </div>
            </div>
            {!w.pending && (
              <IconButton label={`Actions for ${w.name}`} disabled={!idle} aria-haspopup="menu" onClick={(e) => openMenu(e.currentTarget.getBoundingClientRect().right - 210, e.currentTarget.getBoundingClientRect().bottom + 4, menu(w))}>
                <Ellipsis size={18} />
              </IconButton>
            )}
          </div>
        ))}
      </div>
      {creating && <NewWorld onClose={() => setCreating(false)} onCreate={(n, seed, type) => run("The world was not created", () => api.createWorld(s.id, n, seed, type), `${n} is generated on the next start`)} />}
    </div>
  );
}

function NewWorld({ onClose, onCreate }: { onClose: () => void; onCreate: (name: string, seed: string, type: string) => Promise<void> }) {
  const [name, setName] = useState("");
  const [seed, setSeed] = useState("");
  const [type, setType] = useState("minecraft:normal");
  return (
    <Modal
      title="New world"
      width={450}
      onClose={onClose}
      footer={
        <>
          <Button onClick={onClose}>Cancel</Button>
          <Button variant="primary" disabled={!name.trim()} onClick={() => (onClose(), void onCreate(name.trim(), seed, type))}>
            Create and use
          </Button>
        </>
      }
    >
      <div className="flex flex-col gap-4">
        <Field label="Name">
          <input data-focus className="input" value={name} onChange={(e) => setName(e.target.value)} />
        </Field>
        <Field label="Seed (optional)">
          <input className="input" placeholder="Random" value={seed} onChange={(e) => setSeed(e.target.value)} />
        </Field>
        <Field label="World type">
          <select className="input" value={type} onChange={(e) => setType(e.target.value)}>
            <option value="minecraft:normal">Normal</option>
            <option value="minecraft:flat">Flat</option>
            <option value="minecraft:large_biomes">Large biomes</option>
            <option value="minecraft:amplified">Amplified</option>
          </select>
        </Field>
        <p className="text-[13.5px] text-fg3">Your current world stays in the server's folder, so you can switch back.</p>
      </div>
    </Modal>
  );
}
