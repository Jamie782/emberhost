import { useQuery, useQueryClient } from "@tanstack/react-query";
import { ChevronRight, Copy, Download, Ellipsis, File, FileArchive, FileCode2, FileText, Folder, FolderInput, FolderOpen, FolderPlus, PackageOpen, Pencil, Plus, Search, Trash2, Upload } from "lucide-react";
import { Fragment, useEffect, useState } from "react";
import { Button, Empty, ErrorNote, IconButton, Skeletons } from "@/components/ui";
import { api } from "@/services/api";
import { attempt } from "@/services/actions";
import { native } from "@/services/native";
import { ask, openMenu, type MenuItem } from "@/stores/app";
import type { FileEntry, Server } from "@/types";
import { bytes, dateTime, plural } from "@/utils/format";
import { FileEditor } from "./FileEditor";

const TEXT = /\.(properties|ya?ml|json5?|toml|txt|cfg|conf|ini|log|mcmeta|mcfunction|sh|bat|cmd|xml|csv|md|snbt|secret)$|^[^.]+$/i;
const S = 16;

function icon(e: FileEntry) {
  if (e.dir) return <Folder size={19} className="flex-none text-fg2" />;
  const C = /\.(zip|jar|gz)$/i.test(e.name) ? FileArchive : /\.(ya?ml|json5?|toml|properties|cfg|conf)$/i.test(e.name) ? FileCode2 : TEXT.test(e.name) ? FileText : File;
  return <C size={19} className="flex-none text-fg3" />;
}
const join = (dir: string, name: string) => (dir ? `${dir}/${name}` : name);
const parent = (p: string) => p.split("/").slice(0, -1).join("/");

export default function FilesPage({ s, open }: { s: Server; open?: string }) {
  const qc = useQueryClient();
  const isFile = !!open && /\.[a-z]+$/i.test(open);
  const [dir, setDir] = useState(open ? (isFile ? parent(open) : open) : "");
  const [editing, setEditing] = useState<string | null>(isFile ? open : null);
  const [query, setQuery] = useState("");
  const [picked, setPicked] = useState<string[]>([]);
  const [over, setOver] = useState(false);
  const term = query.trim();
  const q = useQuery({ queryKey: ["files", s.id, term ? `?${term}` : dir], queryFn: () => (term ? api.searchFiles(s.id, term) : api.files(s.id, dir)), staleTime: 0 });
  const refresh = () => void qc.invalidateQueries({ queryKey: ["files", s.id] });
  const run = async (what: string, f: () => Promise<unknown>, done?: string) => {
    await attempt(what, f, done);
    setPicked([]);
    refresh();
  };
  const go = (d: string) => {
    setDir(d);
    setQuery("");
    setPicked([]);
  };

  useEffect(() => {
    if (editing) return;
    const sub = native.onDrop({
      over: setOver,
      drop: (paths) => {
        void attempt("The files were not added", () => api.upload(s.id, dir, paths), `${plural(paths.length, "item")} added`).then(() => qc.invalidateQueries({ queryKey: ["files", s.id] }));
      },
    });
    return () => void sub.then((off) => off());
  }, [s.id, dir, editing, qc]);

  if (editing) return <FileEditor s={s} path={editing} onClose={() => setEditing(null)} />;

  const name = async (title: string, label: string, value = "") => {
    const r = await ask({ title, body: "", confirm: value ? "Rename" : "Create", input: { label, value } });
    return r.ok ? r.text : null;
  };
  const upload = async () => {
    const p = await native.pickFiles("Choose files to add");
    if (p?.length) await run("The files were not added", () => api.upload(s.id, dir, p), `${plural(p.length, "file")} added`);
  };
  const remove = async (paths: string[]) => {
    const r = await ask({
      title: paths.length === 1 ? `Delete ${paths[0].split("/").pop()}?` : `Delete ${paths.length} items?`,
      body: "This cannot be undone. Folders are deleted with everything inside.",
      confirm: "Delete",
      danger: true,
    });
    if (r.ok) await run("Not everything was deleted", () => api.deleteFiles(s.id, paths));
  };
  const save = async (e: FileEntry) => {
    const p = await native.saveFile("Save a copy", e.dir ? `${e.name}.zip` : e.name);
    if (p) await run("The copy was not saved", () => api.download(s.id, e.path, p), "Copy saved");
  };
  const act = (e: FileEntry) => (e.dir ? go(e.path) : TEXT.test(e.name) ? setEditing(e.path) : undefined);
  const menu = (e: FileEntry): MenuItem[] => [
    ...(e.dir || TEXT.test(e.name) ? [{ label: e.dir ? "Open" : "Edit", icon: e.dir ? <FolderOpen size={S} /> : <Pencil size={S} />, onClick: () => act(e) }] : []),
    {
      label: "Rename…",
      icon: <Pencil size={S} />,
      onClick: async () => {
        const n = await name("Rename", "Name", e.name);
        if (n && n !== e.name) await run("It was not renamed", () => api.renameFile(s.id, e.path, join(parent(e.path), n)));
      },
    },
    {
      label: "Move…",
      icon: <FolderInput size={S} />,
      onClick: async () => {
        const r = await ask({ title: `Move ${e.name}`, body: "Type a folder inside this server. Use / for the top folder.", confirm: "Move", input: { label: "Folder", value: parent(e.path) || "/" } });
        if (r.ok) await run("It was not moved", () => api.renameFile(s.id, e.path, join(r.text.replace(/^\/+|\/+$/g, ""), e.name)));
      },
    },
    { label: "Duplicate", icon: <Copy size={S} />, onClick: () => void run("It was not duplicated", () => api.duplicateFile(s.id, e.path)) },
    { label: e.dir ? "Save as ZIP…" : "Save a copy…", icon: <Download size={S} />, onClick: () => void save(e) },
    ...(/\.zip$/i.test(e.name) ? [{ label: "Extract here", icon: <PackageOpen size={S} />, onClick: () => void run("The archive was not extracted", () => api.extract(s.id, e.path), "Archive extracted") }] : []),
    { label: "Show in file explorer", icon: <FolderOpen size={S} />, onClick: () => void attempt("The folder could not be opened", () => api.reveal(s.id, e.path)) },
    { label: "", separator: true },
    { label: "Delete…", icon: <Trash2 size={S} />, danger: true, onClick: () => void remove([e.path]) },
  ];
  const crumbs = dir ? dir.split("/") : [];

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="mb-[10px] flex flex-none items-center gap-[8px]">
        <nav className="flex min-w-0 flex-1 items-center overflow-hidden" aria-label="Folder">
          <button type="button" className="rounded-[9px] px-[8px] py-[4px] font-[600] hover:bg-hover" onClick={() => go("")}>
            {s.name}
          </button>
          {crumbs.map((c, i) => (
            <Fragment key={i}>
              <ChevronRight size={15} className="flex-none text-fg3" />
              <button type="button" className="truncate rounded-[9px] px-[8px] py-[4px] font-[550] text-fg2 hover:bg-hover" onClick={() => go(crumbs.slice(0, i + 1).join("/"))}>
                {c}
              </button>
            </Fragment>
          ))}
        </nav>
        {picked.length > 0 && (
          <Button small variant="danger" icon={<Trash2 size={14} />} onClick={() => void remove(picked)}>
            Delete {picked.length}
          </Button>
        )}
        <div className="relative w-[200px] flex-none">
          <Search size={15} className="absolute top-[12px] left-[13px] text-fg3" />
          <input data-search className="input !pl-[36px]" placeholder="Search all files" aria-label="Search all files" value={query} onChange={(e) => setQuery(e.target.value)} />
        </div>
        <IconButton
          label="New folder"
          onClick={async () => {
            const n = await name("New folder", "Name");
            if (n) await run("The folder was not created", () => api.mkdir(s.id, join(dir, n)));
          }}
        >
          <FolderPlus size={18} />
        </IconButton>
        <IconButton
          label="New file"
          onClick={async () => {
            const n = await name("New file", "Name");
            if (n) await run("The file was not created", () => api.createFile(s.id, join(dir, n)));
          }}
        >
          <Plus size={18} />
        </IconButton>
        <IconButton label="Show in file explorer" onClick={() => void attempt("The folder could not be opened", () => api.reveal(s.id, dir))}>
          <FolderOpen size={18} />
        </IconButton>
        <Button icon={<Upload size={15} />} onClick={() => void upload()}>
          Upload
        </Button>
      </div>
      <div className={`relative min-h-0 flex-1 overflow-y-auto rounded-[24px] ${over ? "outline-2 -outline-offset-2 outline-dashed outline-[var(--accent)]" : ""}`}>
        {q.isPending && <Skeletons rows={8} height={46} />}
        {q.error && <ErrorNote error={q.error} retry={refresh} />}
        {q.data?.length === 0 && <Empty title={term ? "Nothing found" : "This folder is empty"} body={term ? undefined : "Drop files here to add them."} />}
        <div className="stack !gap-[2px]">
          {q.data?.map((e) => (
            <div
              key={e.path}
              className="row hoverable !min-h-[46px] !gap-[13px] !py-0"
              onDoubleClick={() => act(e)}
              onContextMenu={(ev) => (ev.preventDefault(), openMenu(ev.clientX, ev.clientY, menu(e)))}
            >
              <input
                type="checkbox"
                className="check !h-[19px] !w-[19px] !rounded-[6px]"
                aria-label={`Select ${e.name}`}
                checked={picked.includes(e.path)}
                onChange={() => setPicked((p) => (p.includes(e.path) ? p.filter((x) => x !== e.path) : [...p, e.path]))}
              />
              {icon(e)}
              <button type="button" className={`min-w-0 flex-1 truncate py-[10px] text-left font-[550] ${e.dir || TEXT.test(e.name) ? "hover:underline" : ""}`} onClick={() => act(e)}>
                {term ? e.path : e.name}
              </button>
              <span className="tnum w-[80px] text-right text-[13.5px] text-fg2">{e.dir ? "" : bytes(e.size)}</span>
              <span className="tnum w-[180px] text-right text-[13.5px] text-fg3">{e.modified ? dateTime(e.modified) : ""}</span>
              <IconButton label="More" aria-haspopup="menu" onClick={(ev) => openMenu(ev.currentTarget.getBoundingClientRect().right - 210, ev.currentTarget.getBoundingClientRect().bottom + 4, menu(e))}>
                <Ellipsis size={17} />
              </IconButton>
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}
