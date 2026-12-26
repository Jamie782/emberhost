import { useQuery } from "@tanstack/react-query";
import { Check, Coffee, Search } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { ErrorNote, Skeletons, Switch, Tag } from "@/components/ui";
import { Slides } from "@/components/ui/Slides";
import { api } from "@/services/api";
import type { Software, Version } from "@/types";
import { formatDate, plural, softwareName } from "@/utils/format";
import { groupVersions, lineOf } from "@/utils/versions";

interface Props {
  software: Software;
  version: string;
  build: string | null;
  onChange: (version: string, build: string | null) => void;
}

/** Arrow keys move between tiles, as they would in a grid. */
function moveFocus(e: React.KeyboardEvent<HTMLDivElement>) {
  const step = { ArrowRight: 1, ArrowLeft: -1, ArrowDown: 2, ArrowUp: -2 }[e.key];
  if (!step) return;
  const all = [...e.currentTarget.querySelectorAll<HTMLElement>(".version-tile")];
  const next = all[all.indexOf(document.activeElement as HTMLElement) + step];
  if (!next) return;
  e.preventDefault();
  next.focus();
}

export function VersionPicker({ software, version, build, onChange }: Props) {
  const [query, setQuery] = useState("");
  const [tests, setTests] = useState(false);
  // The line being looked at; follows the chosen version until one is clicked.
  const [open, setOpen] = useState<string | null>(null);
  const versions = useQuery({ queryKey: ["versions", software], queryFn: () => api.versions(software), staleTime: 600_000 });
  const builds = useQuery({
    queryKey: ["builds", software, version],
    queryFn: () => api.builds(software, version),
    enabled: !!version && software !== "vanilla" && software !== "custom",
    staleTime: 600_000,
  });
  const java = useQuery({ queryKey: ["java-for", software, version], queryFn: () => api.requiredJava(software, version), enabled: !!version, staleTime: Infinity });
  const latest = versions.data?.find((v) => v.stable)?.id;

  useEffect(() => {
    if (versions.data && !versions.data.some((v) => v.id === version)) onChange(latest ?? versions.data[0]?.id ?? "", null);
  }, [versions.data, version, latest, onChange]);

  const lines = useMemo(() => groupVersions((versions.data ?? []).filter((v) => tests || v.stable || v.id === version)), [versions.data, tests, version]);
  const q = query.trim().toLowerCase();
  const found = useMemo(
    () =>
      q
        ? lines
            .flatMap((l) => l.versions)
            .filter((v) => v.id.toLowerCase().includes(q))
            .slice(0, 120)
        : [],
    [lines, q],
  );

  // Bring the chosen line into view once the list is there.
  const rail = useRef<HTMLDivElement>(null);
  const loaded = !!versions.data;
  useEffect(() => {
    rail.current?.querySelector('[aria-current="page"]')?.scrollIntoView({ block: "nearest" });
  }, [loaded, q]);

  if (versions.isPending) return <Skeletons rows={6} height={48} />;
  if (versions.error) return <ErrorNote error={versions.error} retry={() => void versions.refetch()} />;

  const line = lines.find((l) => l.name === open) ?? lines.find((l) => l.name === lineOf(version)) ?? lines[0];
  // Some projects have only test builds for a new Minecraft version. Say so.
  const recommended = builds.data?.find((b) => b.stable);
  const tile = (v: Version) => (
    <button key={v.id} type="button" className="version-tile" aria-pressed={v.id === version} onClick={() => onChange(v.id, null)}>
      <span className="min-w-0 flex-1">
        <span className="tnum block truncate text-[15.5px] font-[640]" title={v.id}>
          {v.id}
        </span>
        <span className="block truncate text-[13px] text-fg3">{v.released ? formatDate(v.released) : v.stable ? "Release" : "Test version"}</span>
      </span>
      {v.id === version ? <Check size={18} strokeWidth={2.4} className="flex-none text-accent" /> : v.id === latest ? <Tag>Latest</Tag> : !v.stable && <Tag color="var(--warning)">Test</Tag>}
    </button>
  );

  return (
    <div className="flex flex-col gap-3">
      <div className="flex items-center gap-4">
        <div className="relative flex-1">
          <Search size={16} className="absolute top-[12px] left-[13px] text-fg3" />
          <input className="input !pl-10" placeholder="Search versions" aria-label="Search versions" value={query} onChange={(e) => setQuery(e.target.value)} />
        </div>
        {versions.data.some((v) => !v.stable) && (
          <label className="flex items-center gap-[10px] text-[14px] text-fg2">
            <Switch label="Show test versions" checked={tests} onChange={setTests} /> Test versions
          </label>
        )}
      </div>

      <div className="card flex h-[272px] overflow-hidden rounded-[20px_20px_7px_7px]">
        {q ? (
          <div className="flex-1 overflow-y-auto p-[10px]" onKeyDown={moveFocus}>
            {found.length ? <div className="grid grid-cols-2 gap-[6px]">{found.map(tile)}</div> : <p className="p-6 text-center text-fg3">No version matches “{query.trim()}”.</p>}
          </div>
        ) : (
          <>
            <div ref={rail} className="w-[158px] flex-none overflow-y-auto border-r border-soft p-[8px] [scrollbar-width:none]">
              <Slides>
                <nav className="flex flex-col gap-[2px]" aria-label="Release lines">
                  {lines.map((l) => (
                    <button key={l.name} type="button" className="side-tab !h-[38px] !gap-2 !px-[13px]" aria-current={l === line ? "page" : undefined} onClick={() => setOpen(l.name)}>
                      <span className="tnum flex-1 truncate">{l.name}</span>
                      <span className="tnum text-[12.5px] font-[450] text-fg3">{l.versions.length}</span>
                    </button>
                  ))}
                </nav>
              </Slides>
            </div>
            <div key={line?.name} className="fade-in min-w-0 flex-1 overflow-y-auto p-[10px]" onKeyDown={moveFocus}>
              {line && (
                <>
                  <p className="px-[6px] pt-[2px] pb-[9px] text-[13.5px] text-fg2">{plural(line.versions.length, "version")}, newest first</p>
                  <div className="grid grid-cols-2 gap-[6px]">{line.versions.map(tile)}</div>
                </>
              )}
            </div>
          </>
        )}
      </div>

      <div className="card -mt-[8px] flex min-h-[64px] items-center gap-4 rounded-[7px_7px_20px_20px] px-[18px] py-[11px]">
        <div className="min-w-0 flex-1">
          <p className="tnum truncate font-[640]">
            {software === "custom" ? "Minecraft" : softwareName[software]} {version}
          </p>
          <p className="flex items-center gap-[6px] text-[13.5px] text-fg2">
            <Coffee size={14} className="flex-none" />
            {java.data ? `Java ${java.data}, downloaded if you don't have it` : java.isPending ? "Checking which Java it needs…" : "Java is chosen when it is installed"}
          </p>
        </div>
        {!!builds.data?.length && (
          <select className="input !w-[246px] flex-none" aria-label={`${softwareName[software]} build`} value={build ?? ""} onChange={(e) => onChange(version, e.target.value || null)}>
            <option value="">{recommended ? `Recommended: ${recommended.label}` : `Newest: ${builds.data[0].label}`}</option>
            {builds.data.slice(0, 80).map((b) => (
              <option key={b.id} value={b.id}>
                {b.label}
              </option>
            ))}
          </select>
        )}
      </div>
      {builds.error && <ErrorNote error={builds.error} retry={() => void builds.refetch()} />}
    </div>
  );
}
