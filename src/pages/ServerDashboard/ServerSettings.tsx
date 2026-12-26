import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useCallback, useEffect, useMemo, useState } from "react";
import { JavaSelect } from "@/components/server/JavaSelect";
import { MemorySlider } from "@/components/server/MemorySlider";
import { Button, Disclosure, ErrorNote, Field, NumberInput, Row, SectionTitle, Skeletons, Switch } from "@/components/ui";
import { useSave } from "@/hooks/useShortcuts";
import { api } from "@/services/api";
import { attempt, removeServer } from "@/services/actions";
import { native } from "@/services/native";
import { openDialog, toast, useApp } from "@/stores/app";
import type { Server } from "@/types";
import { isIdle, isLive, memory, softwareName } from "@/utils/format";

type Props = Record<string, string>;
type Kind = "bool" | "number" | "text" | { options: [string, string][] };

/** The settings people change most. Everything else is one click away in the file. */
const GAME: { key: string; title: string; hint?: string; kind: Kind; fallback: string; min?: number; max?: number }[] = [
  { key: "motd", title: "Message in the server list", kind: "text", fallback: "" },
  { key: "gamemode", title: "Game mode", kind: { options: [["survival", "Survival"], ["creative", "Creative"], ["adventure", "Adventure"], ["spectator", "Spectator"]] }, fallback: "survival" },
  { key: "difficulty", title: "Difficulty", kind: { options: [["peaceful", "Peaceful"], ["easy", "Easy"], ["normal", "Normal"], ["hard", "Hard"]] }, fallback: "easy" },
  { key: "max-players", title: "Maximum players", kind: "number", fallback: "20", min: 1, max: 1000 },
  { key: "view-distance", title: "View distance", hint: "In chunks. Lower is faster.", kind: "number", fallback: "10", min: 3, max: 32 },
  { key: "simulation-distance", title: "Simulation distance", hint: "How far around players the world is active.", kind: "number", fallback: "10", min: 3, max: 32 },
  { key: "white-list", title: "Whitelist", hint: "Only people you add can join.", kind: "bool", fallback: "false" },
  { key: "pvp", title: "PvP", kind: "bool", fallback: "true" },
  { key: "enable-command-block", title: "Command blocks", kind: "bool", fallback: "false" },
  { key: "allow-flight", title: "Allow flight", hint: "Stops players being kicked for flying with mods.", kind: "bool", fallback: "false" },
  { key: "online-mode", title: "Check Minecraft accounts", hint: "Keep this on unless a proxy does it. Off lets anyone use any name.", kind: "bool", fallback: "true" },
];

export default function ServerSettings({ s }: { s: Server }) {
  const qc = useQueryClient();
  const q = useQuery({ queryKey: ["properties", s.id], queryFn: () => api.properties(s.id), staleTime: 0 });
  const [cfg, setCfg] = useState<Partial<Server>>({});
  const [props, setProps] = useState<Props>({});
  const dirty = Object.keys(cfg).length + Object.keys(props).length > 0;
  const v = { ...s, ...cfg };
  const put = (c: Partial<Server>) =>
    setCfg((old) => Object.fromEntries(Object.entries({ ...old, ...c }).filter(([k, val]) => JSON.stringify(val) !== JSON.stringify(s[k as keyof Server]))));
  const port = useQuery({ queryKey: ["port", v.port, s.id], queryFn: () => api.portStatus(v.port, s.id), enabled: "port" in cfg, staleTime: 0 });

  useEffect(() => {
    useApp.setState({ dirty: dirty ? `Your changes to the settings of ${s.name} have not been saved.` : null });
  }, [dirty, s.name]);
  useEffect(() => () => useApp.setState({ dirty: null }), []);

  const save = useCallback(async () => {
    if (!dirty) return;
    const ok = await attempt("The settings were not saved", async () => {
      if (Object.keys(cfg).length) await api.updateServer(s.id, { ...cfg, java_path: "java_path" in cfg ? (cfg.java_path ?? "") : undefined } as never);
      if (Object.keys(props).length) await api.setProperties(s.id, Object.entries(props));
      return true;
    });
    if (!ok) return;
    setCfg({});
    setProps({});
    void qc.invalidateQueries({ queryKey: ["properties", s.id] });
    toast("success", "Settings saved", isLive(s.status) ? "Restart the server to use them." : undefined);
  }, [cfg, props, dirty, s.id, s.status, qc]);
  useSave(useCallback(() => void save(), [save]));

  const values = useMemo(() => ({ ...q.data, ...props }), [q.data, props]);
  const setProp = (key: string, val: string, fallback: string) =>
    setProps((old) => {
      const next = { ...old, [key]: val };
      if (val === (q.data?.[key] ?? fallback)) delete next[key];
      return next;
    });

  return (
    <div className="max-w-[860px] pb-[70px]">
      <SectionTitle>General</SectionTitle>
      <div className="grid grid-cols-2 gap-4">
        <Field label="Name">
          <input className="input" maxLength={60} value={v.name} onChange={(e) => put({ name: e.target.value })} />
        </Field>
        <Field label="Port" hint={port.data ? <span className="text-warning">{port.data}</span> : undefined}>
          <NumberInput value={v.port} min={1} max={65535} onChange={(n) => put({ port: n })} />
        </Field>
        <Field label="Description" className="col-span-2">
          <input className="input" maxLength={500} value={v.description} onChange={(e) => put({ description: e.target.value })} />
        </Field>
      </div>
      <div className="stack mt-5">
        <Row title="Version" hint={`${softwareName[s.software]} ${s.version}${s.build ? `, ${s.build}` : ""}`}>
          <Button small disabled={!isIdle(s.status) || s.software === "custom" || !s.launch} onClick={() => openDialog({ kind: "version", id: s.id })}>
            Change version
          </Button>
        </Row>
        {s.software !== "velocity" && (
          <Row title="Icon" hint="A PNG of exactly 64 × 64 pixels.">
            {s.icon && (
              <Button small variant="ghost" onClick={() => void attempt("The icon was not removed", () => api.setIcon(s.id, null))}>
                Remove
              </Button>
            )}
            <Button
              small
              onClick={async () => {
                const p = await native.pickFile("Choose an icon", ["png"]);
                if (p) await attempt("The icon was not changed", () => api.setIcon(s.id, p), "Icon changed");
              }}
            >
              Choose
            </Button>
          </Row>
        )}
        <Row title="Start with EmberHost" hint="Starts this server whenever EmberHost opens.">
          <Switch label="Start with EmberHost" checked={v.start_with_app} onChange={(x) => put({ start_with_app: x })} />
        </Row>
        <Row title="Restart after a crash" hint="Pauses if it crashes more than 3 times in 10 minutes.">
          <Switch label="Restart after a crash" checked={v.auto_restart} onChange={(x) => put({ auto_restart: x })} />
        </Row>
      </div>

      <SectionTitle>Memory and Java</SectionTitle>
      <div className="card solo flex flex-col gap-5 p-[22px]">
        <MemorySlider value={v.max_ram_mb} exclude={s.id} onChange={(max_ram_mb) => put({ max_ram_mb, min_ram_mb: Math.min(v.min_ram_mb, max_ram_mb) })} />
        <Disclosure title="Advanced">
          <div className="flex flex-col gap-4">
            <Field label="Minimum memory (MB)" hint={`Reserved at start. Currently ${memory(v.min_ram_mb)}.`}>
              <NumberInput value={v.min_ram_mb} min={256} max={v.max_ram_mb} onChange={(min_ram_mb) => put({ min_ram_mb })} />
            </Field>
            <Field label="Java" hint={s.required_java ? `This server needs Java ${s.required_java}${s.required_java >= 17 ? " or newer" : ""}.` : undefined}>
              <JavaSelect value={v.java_path ?? ""} onChange={(p) => put({ java_path: p || null })} />
            </Field>
            <Field label="Extra JVM arguments">
              <input className="input !font-mono !text-[13px]" spellCheck={false} value={v.jvm_args} onChange={(e) => put({ jvm_args: e.target.value })} />
            </Field>
          </div>
        </Disclosure>
      </div>

      {s.software !== "velocity" && (
        <>
          <SectionTitle>Game</SectionTitle>
          {q.isPending ? (
            <Skeletons rows={6} />
          ) : q.error ? (
            <ErrorNote error={q.error} />
          ) : (
            <div className="stack">
              {GAME.map((g) => {
                const val = values[g.key] ?? g.fallback;
                const change = (x: string) => setProp(g.key, x, g.fallback);
                return (
                  <Row key={g.key} title={g.title} hint={g.hint}>
                    {g.kind === "bool" ? (
                      <Switch label={g.title} checked={val === "true"} onChange={(x) => change(String(x))} />
                    ) : g.kind === "number" ? (
                      <div className="w-[110px]">
                        <NumberInput aria-label={g.title} value={Number(val) || Number(g.fallback)} min={g.min!} max={g.max!} onChange={(n) => change(String(n))} />
                      </div>
                    ) : g.kind === "text" ? (
                      <input className="input !w-[380px]" aria-label={g.title} value={val} onChange={(e) => change(e.target.value)} />
                    ) : (
                      <select className="input !w-[180px]" aria-label={g.title} value={val} onChange={(e) => change(e.target.value)}>
                        {g.kind.options.map(([k, l]) => (
                          <option key={k} value={k}>
                            {l}
                          </option>
                        ))}
                      </select>
                    )}
                  </Row>
                );
              })}
            </div>
          )}
          <p className="mt-3 text-[13.5px] text-fg3">Every other option is in server.properties, under Files. Changes apply the next time the server starts.</p>
        </>
      )}

      <SectionTitle>Remove</SectionTitle>
      <div className="stack">
        <Row title="Remove this server" hint="You choose whether its files are deleted too.">
          <Button small variant="danger" disabled={!isIdle(s.status) || s.busy} onClick={() => void removeServer(s.id)}>
            Remove…
          </Button>
        </Row>
      </div>

      {dirty && (
        <div className="fixed bottom-[34px] left-1/2 z-20 flex items-center gap-3 rounded-full border border-line bg-elevated py-[7px] pr-[8px] pl-5" role="region" aria-label="Unsaved changes">
          <span className="mr-2 font-[550]">Unsaved changes</span>
          <Button small onClick={() => (setCfg({}), setProps({}))}>
            Discard
          </Button>
          <Button small variant="primary" onClick={() => void save()}>
            Save
          </Button>
        </div>
      )}
    </div>
  );
}
