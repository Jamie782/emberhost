import { useQuery, useQueryClient } from "@tanstack/react-query";
import { Check, Download, ExternalLink, Search } from "lucide-react";
import { useDeferredValue, useEffect, useState } from "react";
import { Button, Empty, ErrorNote, Field, Modal, Skeletons, Switch } from "@/components/ui";
import { api } from "@/services/api";
import { attempt } from "@/services/actions";
import { toError } from "@/services/backend";
import { native } from "@/services/native";
import { navigate, useApp } from "@/stores/app";
import type { Dependency, Hit, InstallItem, ProviderId, Server } from "@/types";
import { bytes, compact, contentLabel, formatDate, words } from "@/utils/format";
import { Icon } from "./ModsPage";

const NAMES: Record<ProviderId, string> = { modrinth: "Modrinth", hangar: "Hangar", curseforge: "CurseForge" };

export function Browse({ s, live }: { s: Server; live: boolean }) {
  const plugins = contentLabel(s.software) === "Plugins";
  const [provider, setProvider] = useState<ProviderId>("modrinth");
  const [text, setText] = useState("");
  const [query, setQuery] = useState("");
  const [category, setCategory] = useState("");
  const [sort, setSort] = useState("relevance");
  const [match, setMatch] = useState(true);
  const [page, setPage] = useState(0);
  const [open, setOpen] = useState<Hit | null>(null);
  const later = useDeferredValue(text);
  useEffect(() => {
    const t = setTimeout(() => (setQuery(later.trim()), setPage(0)), 300);
    return () => clearTimeout(t);
  }, [later]);
  const q = useQuery({
    queryKey: ["search", s.id, s.version, provider, query, category, sort, match, page],
    queryFn: () => api.search(s.id, { provider, query, category: category || null, match_version: match, sort, page }),
    staleTime: 300_000,
    placeholderData: (old, prev) => (prev?.queryKey[3] === provider ? old : undefined),
  });
  const cats = useQuery({ queryKey: ["categories", s.id, provider], queryFn: () => api.categories(s.id, provider), staleTime: Infinity });
  const have = useQuery({ queryKey: ["content", s.id], queryFn: () => api.content(s.id) });
  const installed = (h: Hit) => have.data?.some((c) => c.origin?.provider === h.provider && c.origin.project === h.project);
  const pages = Math.ceil((q.data?.total ?? 0) / 20);
  const reset = <T,>(f: (v: T) => void) => (v: T) => (f(v), setPage(0));

  return (
    <div>
      <div className="mb-3 flex flex-wrap items-center gap-[8px]">
        <div className="relative min-w-[210px] flex-1">
          <Search size={15} className="absolute top-[12px] left-[13px] text-fg3" />
          <input data-search autoFocus className="input !pl-[36px]" placeholder={`Search ${NAMES[provider]}`} aria-label="Search" value={text} onChange={(e) => setText(e.target.value)} />
        </div>
        <select className="input !w-[140px]" aria-label="Source" value={provider} onChange={(e) => (reset(setProvider)(e.target.value as ProviderId), setCategory(""))}>
          <option value="modrinth">Modrinth</option>
          {plugins && <option value="hangar">Hangar</option>}
          {s.software !== "velocity" && <option value="curseforge">CurseForge</option>}
        </select>
        {!!cats.data?.length && (
          <select className="input !w-[165px]" aria-label="Category" value={category} onChange={(e) => reset(setCategory)(e.target.value)}>
            <option value="">All categories</option>
            {cats.data.map((c) => (
              <option key={c} value={c}>
                {words(c)}
              </option>
            ))}
          </select>
        )}
        <select className="input !w-[150px]" aria-label="Sort by" value={sort} onChange={(e) => reset(setSort)(e.target.value)}>
          <option value="relevance">Best match</option>
          <option value="downloads">Most downloaded</option>
          <option value="updated">Recently updated</option>
          <option value="newest">Newest</option>
        </select>
        {s.software !== "velocity" && (
          <label className="flex items-center gap-[9px] pl-1 text-[14px] text-fg2">
            <Switch label={`Only for ${s.version}`} checked={match} onChange={reset(setMatch)} /> Only for {s.version}
          </label>
        )}
      </div>
      {q.isPending && <Skeletons rows={6} height={74} />}
      {q.error && toError(q.error).code === "api_key" ? (
        <Empty title="CurseForge needs a key" body={toError(q.error).message}>
          <Button onClick={() => void navigate({ page: "settings", section: "advanced" })}>Open Settings</Button>
        </Empty>
      ) : (
        q.error && <ErrorNote error={q.error} retry={() => void q.refetch()} />
      )}
      {q.data?.hits.length === 0 && <Empty title="Nothing found" body={match ? `Try other words, or include projects for other versions than ${s.version}.` : "Try other words."} />}
      <div className={`stack transition-opacity ${q.isPlaceholderData ? "opacity-50" : ""}`}>
        {q.data?.hits.map((h) => (
          <button key={h.project} type="button" className="row !min-h-[74px] text-left" onClick={() => setOpen(h)}>
            <Icon src={h.icon} size={48} />
            <span className="min-w-0 flex-1">
              <span className="flex items-baseline gap-[8px]">
                <span className="truncate text-[16px] font-[620]">{h.title}</span>
                <span className="flex-none text-[13.5px] text-fg3">{h.author}</span>
              </span>
              <span className="block truncate text-[14px] text-fg2">{h.description}</span>
            </span>
            {installed(h) && (
              <span className="flex items-center gap-1 text-[13.5px] text-success">
                <Check size={15} /> Installed
              </span>
            )}
            <span className="tnum flex w-[74px] items-center justify-end gap-[5px] text-[13.5px] text-fg2">
              <Download size={14} /> {compact(h.downloads)}
            </span>
          </button>
        ))}
      </div>
      {pages > 1 && (
        <div className="mt-4 flex items-center justify-center gap-4">
          <Button small disabled={page === 0} onClick={() => setPage(page - 1)}>
            Previous
          </Button>
          <span className="tnum text-[14px] text-fg2">
            Page {page + 1} of {pages}
          </span>
          <Button small disabled={page + 1 >= pages} onClick={() => setPage(page + 1)}>
            Next
          </Button>
        </div>
      )}
      {open && <Project s={s} hit={open} live={live} onClose={() => setOpen(null)} />}
    </div>
  );
}

function Project({ s, hit, live, onClose }: { s: Server; hit: Hit; live: boolean; onClose: () => void }) {
  const qc = useQueryClient();
  const q = useQuery({ queryKey: ["releases", s.id, s.version, hit.provider, hit.project], queryFn: () => api.releases(s.id, hit.provider, hit.project), staleTime: 300_000 });
  const [pick, setPick] = useState<string | null>(null);
  const [skip, setSkip] = useState<string[]>([]);
  const [busy, setBusy] = useState(false);
  const have = useApp(() => qc.getQueryData<{ origin: { project: string } | null }[]>(["content", s.id]));
  const r = q.data?.find((v) => v.id === pick) ?? q.data?.find((v) => v.channel === "release") ?? q.data?.[0];
  const missing = (r?.dependencies ?? []).filter((d) => d.required && !have?.some((h) => h.origin?.project === d.project));
  const extra = missing.filter((d): d is Dependency & { release: NonNullable<Dependency["release"]> } => !!d.release?.url);
  const manual = missing.filter((d) => !d.release?.url);
  const chosen = extra.filter((d) => !skip.includes(d.project));

  const install = async () => {
    if (!r) return;
    setBusy(true);
    const items: InstallItem[] = [
      ...chosen.map((d) => ({ provider: hit.provider, project: d.project, title: d.title, icon: d.icon, release: d.release })),
      { provider: hit.provider, project: hit.project, title: hit.title, icon: hit.icon, release: r },
    ];
    const ok = await attempt(`${hit.title} was not installed`, async () => (await api.install(s.id, items), true), `${hit.title} installed`);
    setBusy(false);
    void qc.invalidateQueries({ queryKey: ["content", s.id] });
    if (ok) onClose();
  };
  return (
    <Modal
      title={hit.title}
      width={560}
      onClose={onClose}
      locked={busy}
      footer={
        <>
          {live && <span className="flex-1 text-[14px] text-warning">Stop the server to install this.</span>}
          <Button icon={<ExternalLink size={15} />} onClick={() => void native.openExternal(hit.url)}>
            View on {NAMES[hit.provider]}
          </Button>
          <Button variant="primary" disabled={!r?.url || live || busy} onClick={() => void install()}>
            {busy ? "Installing…" : chosen.length ? `Install with ${chosen.length} more` : "Install"}
          </Button>
        </>
      }
    >
      <div className="flex gap-4">
        <Icon src={hit.icon} size={62} />
        <div className="min-w-0">
          <p>{hit.description}</p>
          <p className="mt-1 text-[13.5px] text-fg3">
            By {hit.author} · {compact(hit.downloads)} downloads
          </p>
        </div>
      </div>
      <div className="mt-5 flex flex-col gap-4">
        {q.isPending && <Skeletons rows={2} height={42} />}
        {q.error && <ErrorNote error={q.error} retry={() => void q.refetch()} />}
        {q.data?.length === 0 && <p className="text-warning">There is no version for {s.version} on this server software.</p>}
        {r && (
          <Field
            label="Version"
            hint={r.url ? `${formatDate(r.date)} · ${bytes(r.size)} · ${r.checksum ? `verified with ${r.checksum.algo.toUpperCase()}` : "no published checksum"}` : <span className="text-warning">The author only allows downloads from the project's website.</span>}
          >
            <select className="input" value={r.id} onChange={(e) => setPick(e.target.value)}>
              {q.data!.map((v) => (
                <option key={v.id} value={v.id}>
                  {v.version}
                  {v.channel !== "release" ? ` (${v.channel})` : ""}
                </option>
              ))}
            </select>
          </Field>
        )}
        {extra.length > 0 && (
          <div>
            <p className="mb-2 text-[13.5px] font-[550] text-fg2">Also needed</p>
            <div className="stack">
              {extra.map((d) => (
                <label key={d.project} className="row !min-h-[50px]">
                  <input type="checkbox" className="check" checked={!skip.includes(d.project)} onChange={() => setSkip((x) => (x.includes(d.project) ? x.filter((y) => y !== d.project) : [...x, d.project]))} />
                  <Icon src={d.icon} size={30} />
                  <span className="flex-1 font-[550]">{d.title}</span>
                  <span className="text-[13.5px] text-fg3">{d.release.version}</span>
                </label>
              ))}
            </div>
          </div>
        )}
        {manual.length > 0 && <p className="text-warning">You also need {manual.map((d) => d.title).join(", ")}. Install {manual.length > 1 ? "them" : "it"} separately.</p>}
      </div>
    </Modal>
  );
}
