export type Software = "vanilla" | "paper" | "purpur" | "fabric" | "quilt" | "forge" | "neoforge" | "velocity" | "custom";
export type Status = "installing" | "stopped" | "starting" | "running" | "stopping" | "restarting" | "crashed" | "updating" | "failed";

export interface BackupPolicy {
  enabled: boolean;
  every_hours: number;
  max_count: number;
  max_total_gb: number;
  world_only: boolean;
}

export interface Server {
  id: string;
  name: string;
  description: string;
  software: Software;
  version: string;
  build: string | null;
  dir: string;
  owns_dir: boolean;
  launch: { kind: string; path: string } | null;
  java_path: string | null;
  required_java: number | null;
  min_ram_mb: number;
  max_ram_mb: number;
  jvm_args: string;
  port: number;
  auto_restart: boolean;
  start_with_app: boolean;
  backup_policy: BackupPolicy;
  created_at: string;
  last_started_at: string | null;
  pending: object | null;
  status: Status;
  players: number;
  max_players: number | null;
  started_at: number | null;
  icon: string | null;
  eula: boolean;
  orphaned: boolean;
  missing: boolean;
  busy: boolean;
}

export type ServerChanges = Partial<
  Pick<Server, "name" | "description" | "min_ram_mb" | "max_ram_mb" | "jvm_args" | "port" | "auto_restart" | "start_with_app" | "backup_policy"> & { java_path: string }
>;

export interface Sample {
  time: number;
  cpu: number;
  memory: number;
  players: number;
  tps: number | null;
  mspt: number | null;
}
export interface Metrics {
  servers: Record<string, Sample>;
  memory_used: number;
}

export interface ConsoleLine {
  seq: number;
  time: number;
  stream: "stdout" | "stderr" | "input" | "system";
  text: string;
}

export interface Progress {
  id: string;
  step: "directory" | "java" | "download" | "verify" | "dependencies" | "configuration" | "finish";
  detail: string;
  done: number;
  total: number | null;
  state: "running" | "done" | "failed" | "cancelled";
  error: string | null;
}

export interface CreateRequest {
  name: string;
  description: string;
  icon: string | null;
  parent_dir: string | null;
  software: Software;
  version: string;
  build: string | null;
  custom_jar: string | null;
  min_ram_mb: number;
  max_ram_mb: number;
  java_path: string | null;
  jvm_args: string;
  port: number;
  properties: [string, string][];
  eula_accepted: boolean;
}

export interface Version {
  id: string;
  stable: boolean;
  released: string | null;
}
export interface Build {
  id: string;
  label: string;
  stable: boolean;
}
export interface JavaRuntime {
  path: string;
  major: number;
  version: string;
  vendor: string;
  arch: string;
  managed: boolean;
}

export interface Finding {
  id: string;
  cause: string;
  fix: string;
  lines: string[];
}
export interface CrashReport {
  id: string;
  server_id: string;
  server_name: string;
  created_at: string;
  kind: "failed_start" | "crash" | "forced";
  exit_code: number | null;
  uptime_secs: number | null;
  software: string;
  version: string;
  java: string | null;
  findings: Finding[];
  tail: string[];
  crash_file: string | null;
}

export interface Player {
  name: string;
  uuid: string | null;
  online: boolean;
  joined_at: number | null;
  op: boolean;
  whitelisted: boolean;
  banned: boolean;
  ban_reason: string | null;
  playtime_secs: number | null;
}
export type PlayerAction = "kick" | "ban" | "unban" | "whitelist" | "unwhitelist" | "op" | "deop" | "gamemode" | "teleport" | "message";

export interface FileEntry {
  name: string;
  path: string;
  dir: boolean;
  size: number;
  modified: number | null;
}
export interface World {
  name: string;
  active: boolean;
  pending: boolean;
  size: number;
  modified: number | null;
  companions: string[];
}
export interface Backup {
  id: string;
  server_id: string;
  server_name: string;
  name: string;
  created_at: string;
  path: string;
  size: number;
  software: string;
  version: string;
  world_only: boolean;
  trigger: string;
  missing: boolean;
}

export type ProviderId = "modrinth" | "hangar" | "curseforge";
export interface InstalledContent {
  file: string;
  name: string;
  version: string | null;
  description: string | null;
  enabled: boolean;
  size: number;
  origin: { provider: ProviderId; project: string; title: string; version: string; icon: string | null } | null;
  recognised: boolean;
}
export interface Hit {
  provider: ProviderId;
  project: string;
  title: string;
  description: string;
  author: string;
  icon: string | null;
  downloads: number;
  url: string;
}
export interface Release {
  id: string;
  version: string;
  channel: string;
  date: string;
  game_versions: string[];
  file_name: string;
  size: number;
  url: string | null;
  checksum: { algo: string; hex: string } | null;
  dependencies: Dependency[];
}
export interface Dependency {
  project: string;
  title: string;
  icon: string | null;
  required: boolean;
  release: Release | null;
}
export interface ContentUpdate {
  file: string;
  project: string;
  release: Release;
}
export interface InstallItem {
  provider: ProviderId;
  project: string;
  title: string;
  icon: string | null;
  release: Release;
  replaces?: string;
}

export interface NetworkInfo {
  port: number;
  local: string;
  lan: string | null;
  bound_ip: string | null;
  online_mode: boolean;
  whitelist: boolean;
  bedrock_port: number | null;
  geyser: boolean;
  floodgate: boolean;
  public_address: string | null;
  domain_target: string | null;
  domains: Domain[];
}
export interface DnsRecord {
  kind: "A" | "SRV";
  name: string;
  value: string;
  /** Priority, weight and port. */
  srv: [number, number, number] | null;
}
export interface DomainCheck {
  ok: boolean;
  message: string;
  target: string;
  checked_at: string;
}
export interface Domain {
  name: string;
  records: DnsRecord[];
  check: DomainCheck | null;
}
export interface Ping {
  ok: boolean;
  latency_ms: number | null;
  version: string | null;
  players: number | null;
  error: string | null;
}
export interface PublicCheck {
  address: string;
  reachable: boolean;
  checked_at: string;
}
export interface Tunnel {
  server_id: string;
  state: "connecting" | "open" | "failed" | "closed";
  address: string | null;
  error: string | null;
}
export interface Launchers {
  official: string | null;
  prism: string | null;
  instances: { id: string; name: string; version: string | null }[];
}

export interface Preferences {
  launch_on_startup: boolean;
  minimise_to_tray: boolean;
  close_behaviour: "ask" | "tray" | "stop_and_quit";
  server_dir: string | null;
  notifications: boolean;
  auto_update_check: boolean;
  theme: "dark" | "light" | "system";
  accent: string;
  sidebar_width: number;
  sidebar_collapsed: boolean;
  compact: boolean;
  reduce_motion: boolean;
  ui_scale: number;
  ambient_glow: boolean;
  java_paths: string[];
  default_java: string | null;
  default_jvm_args: string;
  default_min_ram_mb: number;
  default_max_ram_mb: number;
  memory_budget_mb: number;
  default_port: number;
  auto_restart: boolean;
  stop_timeout_secs: number;
  backup_dir: string | null;
  compression_level: number;
  backup_policy: BackupPolicy;
  launcher_path: string | null;
  prism_path: string | null;
  ngrok_path: string | null;
  developer_mode: boolean;
}

export interface AppInfo {
  version: string;
  target: string;
  debug: boolean;
  data_dir: string;
  server_dir: string;
  backup_dir: string;
  update_feed: boolean;
  system: { total_memory_mb: number; available_memory_mb: number; budget_mb: number; cpus: number; os: string; arch: string };
}
export interface UpdateInfo {
  configured: boolean;
  latest: string | null;
  newer: boolean;
  url: string | null;
}
export interface Detected {
  software: Software;
  version: string | null;
  required_java: number | null;
  port: number;
  jars: string[];
}

export type Tab = "dashboard" | "console" | "players" | "files" | "worlds" | "content" | "backups" | "network" | "settings" | "crash";
export type Route =
  | { page: "overview" }
  | { page: "play" }
  | { page: "help"; topic?: string }
  | { page: "settings"; section?: string }
  | { page: "server"; id: string; tab: Tab; path?: string };
