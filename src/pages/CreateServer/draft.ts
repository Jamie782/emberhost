import type { CreateRequest, Software } from "@/types";

export interface Draft {
  name: string;
  description: string;
  icon: string | null;
  dir: string;
  software: Software;
  jar: string | null;
  version: string;
  build: string | null;
  min: number;
  max: number;
  java: string;
  jvm: string;
  port: number;
  players: number;
  world: {
    name: string;
    seed: string;
    gamemode: string;
    difficulty: string;
    hardcore: boolean;
    structures: boolean;
    type: string;
    pvp: boolean;
    commandBlocks: boolean;
    view: number;
    simulation: number;
    whitelist: boolean;
    online: boolean;
  };
  eula: boolean;
}

export const DEFAULTS: Draft = {
  name: "",
  description: "",
  icon: null,
  dir: "",
  software: "paper",
  jar: null,
  version: "",
  build: null,
  min: 1024,
  max: 3072,
  java: "",
  jvm: "",
  port: 25565,
  players: 20,
  world: {
    name: "world",
    seed: "",
    gamemode: "survival",
    difficulty: "normal",
    hardcore: false,
    structures: true,
    type: "minecraft:normal",
    pvp: true,
    commandBlocks: false,
    view: 10,
    simulation: 10,
    whitelist: false,
    online: true,
  },
  eula: false,
};

export function toRequest(d: Draft): CreateRequest {
  const w = d.world;
  const properties: [string, string][] =
    d.software === "velocity"
      ? []
      : Object.entries({
          motd: d.description.trim() || d.name.trim(),
          "level-name": w.name.trim(),
          "level-seed": w.seed.trim(),
          "level-type": w.type,
          gamemode: w.gamemode,
          difficulty: w.difficulty,
          hardcore: w.hardcore,
          "generate-structures": w.structures,
          pvp: w.pvp,
          "enable-command-block": w.commandBlocks,
          "view-distance": w.view,
          "simulation-distance": w.simulation,
          "white-list": w.whitelist,
          "enforce-whitelist": w.whitelist,
          "online-mode": w.online,
          "max-players": d.players,
        }).map(([k, v]) => [k, String(v)]);
  return {
    name: d.name.trim(),
    description: d.description.trim(),
    icon: d.icon,
    parent_dir: d.dir || null,
    software: d.software,
    version: d.version,
    build: d.build,
    custom_jar: d.software === "custom" ? d.jar : null,
    min_ram_mb: Math.min(d.min, d.max),
    max_ram_mb: d.max,
    java_path: d.java || null,
    jvm_args: d.jvm,
    port: d.port,
    properties,
    eula_accepted: d.eula,
  };
}
