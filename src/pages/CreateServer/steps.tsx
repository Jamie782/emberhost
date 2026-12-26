import { useQuery } from "@tanstack/react-query";
import { Check, FileCode2, FolderOpen, ImagePlus } from "lucide-react";
import { JavaSelect } from "@/components/server/JavaSelect";
import { MemorySlider } from "@/components/server/MemorySlider";
import { VersionPicker } from "@/components/server/VersionPicker";
import { Button, Disclosure, Field, NumberInput, Row, Switch, Tag } from "@/components/ui";
import { api } from "@/services/api";
import { native } from "@/services/native";
import { useApp } from "@/stores/app";
import type { Software } from "@/types";
import { memory, softwareName } from "@/utils/format";
import type { Draft } from "./draft";
import { useCallback } from "react";

export interface StepProps {
  draft: Draft;
  set: (c: Partial<Draft>) => void;
}

export function InfoStep({ draft: d, set }: StepProps) {
  const home = useApp((s) => s.info?.server_dir);
  return (
    <div className="flex flex-col gap-5">
      <Field label="Server name">
        <input data-focus className="input !h-[46px] !text-[16px]" maxLength={60} placeholder="Survival with friends" value={d.name} onChange={(e) => set({ name: e.target.value })} />
      </Field>
      <Field label="Description (optional)" hint="Shown under the name in Minecraft's server list.">
        <input className="input" maxLength={200} value={d.description} onChange={(e) => set({ description: e.target.value })} />
      </Field>
      <div className="stack">
        <Row title="Server icon" hint={d.icon ? d.icon.split(/[\\/]/).pop() : "A PNG of exactly 64 × 64 pixels. Optional."}>
          {d.icon && (
            <Button small variant="ghost" onClick={() => set({ icon: null })}>
              Remove
            </Button>
          )}
          <Button small icon={<ImagePlus size={15} />} onClick={async () => set({ icon: (await native.pickFile("Choose an icon", ["png"])) ?? d.icon })}>
            Choose
          </Button>
        </Row>
        <Row title="Install in" hint={<span className="block truncate" title={d.dir || home}>{d.dir || home}</span>}>
          <Button small icon={<FolderOpen size={15} />} onClick={async () => set({ dir: (await native.pickFolder("Choose where to install")) ?? d.dir })}>
            Change
          </Button>
        </Row>
      </div>
      {/onedrive|dropbox|google drive/i.test(d.dir) && <p className="text-[14px] text-warning">Cloud sync can damage a world while the server is writing to it. A folder that is not synced is safer.</p>}
    </div>
  );
}

const SOFTWARE: [Software, string, string?][] = [
  ["vanilla", "The original Minecraft experience, straight from Mojang."],
  ["paper", "Better performance, plus plugins. Friends join with normal Minecraft.", "Recommended"],
  ["fabric", "Lightweight mods. Quick to update to new Minecraft versions.", "Best for light mods"],
  ["neoforge", "Large content mods for modern Minecraft.", "Best for modpacks"],
  ["forge", "The long-running mod loader, best for older modpacks."],
  ["purpur", "Paper with many extra gameplay settings."],
  ["quilt", "A Fabric relative that runs most Fabric mods."],
  ["velocity", "Connects several servers behind one address."],
  ["custom", "Bring a server JAR of your own."],
];

export function SoftwareStep({ draft: d, set }: StepProps) {
  return (
    <div role="radiogroup" aria-label="Server software" className="grid grid-cols-2 gap-[6px]">
      {SOFTWARE.map(([id, text, tag], i) => {
        const on = d.software === id;
        const r = ["20px 6px 6px 6px", "6px 20px 6px 6px"][i] ?? (i === SOFTWARE.length - 1 ? "6px 6px 20px 20px" : "6px");
        return (
          <button
            key={id}
            type="button"
            role="radio"
            aria-checked={on}
            style={{ borderRadius: r, borderColor: on ? "var(--accent)" : undefined }}
            className={`card flex flex-col px-[17px] py-[13px] text-left transition-colors hover:bg-button ${i === SOFTWARE.length - 1 ? "col-span-2" : ""}`}
            onClick={() => set({ software: id, version: d.software === id ? d.version : "", build: null })}
          >
            <span className="flex items-center gap-[9px] text-[16px] font-[630]">
              {softwareName[id]}
              {tag && <Tag>{tag}</Tag>}
              <span className="flex-1" />
              {on && <Check size={18} strokeWidth={2.4} className="text-accent" />}
            </span>
            <span className="mt-[2px] text-[13.5px] text-fg2">{text}</span>
          </button>
        );
      })}
      {d.software === "custom" && (
        <div className="col-span-2 mt-2 flex items-center gap-3">
          <Button icon={<FileCode2 size={16} />} onClick={async () => set({ jar: (await native.pickFile("Choose the server JAR", ["jar"])) ?? d.jar })}>
            Choose JAR
          </Button>
          <span className="min-w-0 truncate text-fg2">{d.jar ?? "Only run JARs from sources you trust. They can do anything your account can."}</span>
        </div>
      )}
    </div>
  );
}

export function VersionStep({ draft: d, set }: StepProps) {
  const change = useCallback((version: string, build: string | null) => set({ version, build }), [set]);
  return (
    <>
      {d.software === "custom" && <p className="mb-4 text-fg2">Which Minecraft version is your JAR made for? This decides which Java it runs on.</p>}
      <VersionPicker software={d.software} version={d.version} build={d.build} onChange={change} />
    </>
  );
}

export function ResourcesStep({ draft: d, set }: StepProps) {
  const port = useQuery({ queryKey: ["port", d.port], queryFn: () => api.portStatus(d.port), staleTime: 0 });
  return (
    <div className="flex flex-col gap-6">
      <MemorySlider value={d.max} onChange={(max) => set({ max, min: Math.min(d.min, max) })} />
      <div className="grid grid-cols-2 gap-4">
        <Field label="Port" hint={port.data ? <span className="text-warning">{port.data}</span> : "Players add this to the address if it is not 25565."}>
          <NumberInput value={d.port} min={1024} max={65535} onChange={(v) => set({ port: v })} />
        </Field>
        {d.software !== "velocity" && (
          <Field label="Maximum players">
            <NumberInput value={d.players} min={1} max={1000} onChange={(players) => set({ players })} />
          </Field>
        )}
      </div>
      <Disclosure title="Advanced">
        <div className="flex flex-col gap-4">
          <Field label="Minimum memory (MB)" hint={`Reserved as soon as the server starts. Currently ${memory(d.min)}.`}>
            <NumberInput value={d.min} min={256} max={d.max} onChange={(min) => set({ min })} />
          </Field>
          <Field label="Java">
            <JavaSelect value={d.java} onChange={(java) => set({ java })} />
          </Field>
          <Field label="Extra JVM arguments" hint="Leave empty unless you know you need them.">
            <input className="input !font-mono !text-[13px]" spellCheck={false} placeholder="-XX:+UseZGC" value={d.jvm} onChange={(e) => set({ jvm: e.target.value })} />
          </Field>
        </div>
      </Disclosure>
    </div>
  );
}

export function WorldStep({ draft: d, set }: StepProps) {
  const w = d.world;
  const put = (c: Partial<Draft["world"]>) => set({ world: { ...w, ...c } });
  const toggle = (key: "hardcore" | "structures" | "pvp" | "commandBlocks" | "whitelist" | "online", title: string, hint: string) => (
    <Row title={title} hint={hint}>
      <Switch label={title} checked={w[key]} onChange={(v) => put({ [key]: v })} />
    </Row>
  );
  return (
    <div className="flex flex-col gap-5">
      <div className="grid grid-cols-2 gap-4">
        <Field label="World name">
          <input className="input" value={w.name} maxLength={60} onChange={(e) => put({ name: e.target.value })} />
        </Field>
        <Field label="Seed (optional)">
          <input className="input" value={w.seed} placeholder="Random" onChange={(e) => put({ seed: e.target.value })} />
        </Field>
        <Field label="Game mode">
          <select className="input" value={w.gamemode} onChange={(e) => put({ gamemode: e.target.value })}>
            <option value="survival">Survival</option>
            <option value="creative">Creative</option>
            <option value="adventure">Adventure</option>
            <option value="spectator">Spectator</option>
          </select>
        </Field>
        <Field label="Difficulty">
          <select className="input" value={w.difficulty} disabled={w.hardcore} onChange={(e) => put({ difficulty: e.target.value })}>
            <option value="peaceful">Peaceful</option>
            <option value="easy">Easy</option>
            <option value="normal">Normal</option>
            <option value="hard">Hard</option>
          </select>
        </Field>
        <Field label="World type">
          <select className="input" value={w.type} onChange={(e) => put({ type: e.target.value })}>
            <option value="minecraft:normal">Normal</option>
            <option value="minecraft:flat">Flat</option>
            <option value="minecraft:large_biomes">Large biomes</option>
            <option value="minecraft:amplified">Amplified</option>
          </select>
        </Field>
        <div className="grid grid-cols-2 gap-4">
          <Field label="View distance">
            <NumberInput value={w.view} min={3} max={32} onChange={(view) => put({ view })} />
          </Field>
          <Field label="Simulation">
            <NumberInput value={w.simulation} min={3} max={32} onChange={(simulation) => put({ simulation })} />
          </Field>
        </div>
      </div>
      <div className="stack">
        {toggle("whitelist", "Whitelist", "Only people you add can join.")}
        {toggle("pvp", "PvP", "Players can hurt each other.")}
        {toggle("structures", "Structures", "Generate villages, temples and more.")}
        {toggle("hardcore", "Hardcore", "One life each, on hard difficulty.")}
        {toggle("commandBlocks", "Command blocks", "Allow blocks that run commands.")}
        {toggle("online", "Check Minecraft accounts", "Keeps impostors out. Leave this on unless a proxy does it.")}
      </div>
    </div>
  );
}
