/**
 * Development-only fixture that reproduces the reference layout. It replaces
 * the native side in a browser (`npm run demo`) and is loaded only when
 * `import.meta.env.DEV` is true, so production builds cannot contain it.
 */
import { setBackend } from "@/services/backend";
import type { AppInfo, ConsoleLine, CrashReport, Preferences, Sample, Server, Software, Status } from "@/types";

const policy = { enabled: false, every_hours: 24, max_count: 10, max_total_gb: 0, world_only: false };
const server = (id: string, name: string, software: Software, version: string, ram: number, status: Status, port: number): Server => ({
  id, name, software, version, status, port, description: "", build: null, dir: `C:\\Users\\Demo\\EmberHost\\servers\\${name}`, owns_dir: true, launch: { kind: "jar", path: "server.jar" },
  java_path: null, required_java: 21, min_ram_mb: 1024, max_ram_mb: ram, jvm_args: "", auto_restart: false, start_with_app: false, backup_policy: policy, created_at: "2026-01-04T10:00:00Z",
  last_started_at: "2026-01-04T10:00:00Z", pending: null, players: 0, max_players: 20, started_at: null, icon: null, eula: true, orphaned: false, missing: false, busy: false,
});

const servers = [
  server("a", "Survival SMP", "fabric", "26.2", 3072, "crashed", 25565),
  server("b", "Creative World", "paper", "26.3", 1024, "stopped", 25566),
  server("c", "Modded Network", "neoforge", "26.3", 5120, "stopped", 25567),
  server("d", "Testing Server", "vanilla", "26.3", 1024, "stopped", 25568),
];

const crash: CrashReport = {
  id: "x", server_id: "a", server_name: "Survival SMP", created_at: "2026-01-04T12:30:00Z", kind: "crash", exit_code: 1, uptime_secs: 5400, software: "Fabric", version: "26.2", java: "25.0.1", crash_file: null,
  findings: [], tail: ["[12:29:58] [Server thread/INFO]: Saving the game", "[12:30:00] [Server thread/ERROR]: Encountered an unexpected exception"],
};

const prefs: Preferences = {
  launch_on_startup: false, minimise_to_tray: false, close_behaviour: "ask", server_dir: null, notifications: true, auto_update_check: true, theme: "dark", accent: "#BC414C", sidebar_width: 300,
  sidebar_collapsed: false, compact: false, reduce_motion: false, ui_scale: 100, ambient_glow: true, java_paths: [], default_java: null, default_jvm_args: "", default_min_ram_mb: 1024, default_max_ram_mb: 3072,
  memory_budget_mb: 0, default_port: 25565, auto_restart: false, stop_timeout_secs: 60, backup_dir: null, compression_level: 6, backup_policy: policy, launcher_path: null, prism_path: null, ngrok_path: null, developer_mode: false,
};
const info: AppInfo = {
  version: "0.1.0", target: "windows x86_64", debug: true, data_dir: "C:\\Users\\Demo\\AppData\\Local\\EmberHost", server_dir: "C:\\Users\\Demo\\EmberHost\\servers", backup_dir: "C:\\Users\\Demo\\EmberHost\\backups", update_feed: false,
  system: { total_memory_mb: 24576, available_memory_mb: 15000, budget_mb: 18432, cpus: 12, os: "Windows 11", arch: "x86_64" },
};

const console_: ConsoleLine[] = [
  "[12:00:00 INFO]: Starting minecraft server version 26.3", "[12:00:01 WARN]: Can't keep up! Is the server overloaded?", "[12:00:02 INFO]: \x1b[32mDone (2.104s)!\x1b[0m For help, type \"help\"",
  "[12:00:09 INFO]: Alex joined the game", "[12:00:14 ERROR]: Could not pass event PlayerMoveEvent",
].map((text, seq) => ({ seq, time: Date.parse("2026-01-04T12:00:00") + seq * 1000, stream: "stdout", text }));

export function install() {
  const q = new URLSearchParams(location.search);
  const handlers: Record<string, Set<(p: unknown) => void>> = {};
  const emit = (e: string, p: unknown) => handlers[e]?.forEach((h) => h(p));
  if (q.get("demo") === "empty") servers.length = 0;
  if (q.has("live")) servers.forEach((s, i) => Object.assign(s, { status: (["running", "running", "starting", "installing"] as Status[])[i], players: i === 0 ? 3 : 0, started_at: Date.now() - 5400_000 }));
  const change = (id: string, c: Partial<Server>) => {
    const s = servers.find((x) => x.id === id)!;
    Object.assign(s, c);
    emit("server", { ...s });
  };
  const sample = (time: number): Sample => ({ time, cpu: 12 + 6 * Math.sin(time / 40000), memory: (1.4 + 0.2 * Math.sin(time / 90000)) * 1024 ** 3, players: 3, tps: 20, mspt: 4.2 });
  setInterval(() => {
    const live = servers.filter((s) => s.status === "running");
    if (live.length) emit("metrics", { servers: Object.fromEntries(live.map((s) => [s.id, sample(Date.now())])), memory_used: live.length * 1.4 * 1024 ** 3 });
  }, 2000);

  const answers: Record<string, (a: Record<string, never>) => unknown> = {
    list_servers: () => servers.map((s) => ({ ...s })),
    get_preferences: () => prefs,
    set_preferences: (a) => Object.assign(prefs, a.preferences),
    app_info: () => info,
    list_crashes: () => (servers.length && !q.has("live") ? [crash] : []),
    dismiss_crash: (a) => emit("crash-dismissed", a.id),
    memory_plan: () => 0,
    start_server: (a) => {
      change(a.id, { status: "starting" });
      emit("crash-dismissed", a.id);
      setTimeout(() => change(a.id, { status: "running", started_at: Date.now() }), 1500);
    },
    stop_server: (a) => {
      change(a.id, { status: "stopping" });
      setTimeout(() => change(a.id, { status: "stopped", started_at: null }), 1200);
    },
    get_console: () => console_,
    get_history: () => Array.from({ length: 150 }, (_, i) => sample(Date.now() - (150 - i) * 2000)),
    disk_usage: () => 1.2 * 1024 ** 3,
    get_properties: () => ({ "max-players": "20", motd: "A Minecraft Server", "online-mode": "true", difficulty: "normal", gamemode: "survival", "view-distance": "10", pvp: "true", "white-list": "false" }),
    list_players: () => [
      { name: "Alex", uuid: "069a79f4-44e9-4726-a5be-fca90e38aaf5", online: true, joined_at: Date.now() - 900_000, op: true, whitelisted: true, banned: false, ban_reason: null, playtime_secs: 86000 },
      { name: "Steve", uuid: null, online: false, joined_at: null, op: false, whitelisted: false, banned: true, ban_reason: "Griefing", playtime_secs: null },
    ],
    fs_list: () => [
      { name: "world", path: "world", dir: true, size: 0, modified: Date.now() },
      { name: "server.properties", path: "server.properties", dir: false, size: 1240, modified: Date.now() },
    ],
    fs_read: () => "#Minecraft server properties\nmotd=A Minecraft Server\nserver-port=25565\n",
    list_worlds: () => [{ name: "world", active: true, pending: false, size: 340_000_000, modified: Date.now(), companions: ["world_nether"] }],
    list_backups: () => [{ id: "k", server_id: "a", server_name: "Survival SMP", name: "Manual backup", created_at: "2026-01-04T09:00:00Z", path: "", size: 210_000_000, software: "Fabric", version: "26.2", world_only: false, trigger: "manual", missing: false }],
    list_content: () => [{ file: "a.jar", name: "Fabric API", version: "0.120", description: "Core hooks", enabled: true, size: 2_400_000, origin: null, recognised: true }],
    search_content: () => ({ total: 0, hits: [] }),
    content_categories: () => ["adventure", "optimization"],
    network_info: () => ({ port: 25565, local: "localhost", lan: "192.168.1.20", bound_ip: null, online_mode: true, whitelist: false, bedrock_port: null, geyser: false, floodgate: false, public_address: "203.0.113.5:25570", domain_target: "203.0.113.5:25570", domains: [
      { name: "play.example.com", check: null, records: [{ kind: "A", name: "play.example.com", value: "203.0.113.5", srv: null }, { kind: "SRV", name: "_minecraft._tcp.play.example.com", value: "play.example.com", srv: [0, 5, 25570] }] },
      { name: "mc.example.net", check: { ok: true, message: "Leads to 203.0.113.5:25570.", target: "203.0.113.5:25570", checked_at: "2026-01-04T09:00:00Z" }, records: [{ kind: "A", name: "mc.example.net", value: "203.0.113.5", srv: null }] },
    ] }),
    ping_server: () => ({ ok: true, latency_ms: 2, version: "26.3", players: 3, error: null }),
    tunnel_status: () => null,
    list_launchers: () => ({ official: "C:\\XboxGames\\Minecraft Launcher\\Content\\Minecraft.exe", prism: null, instances: [] }),
    list_java: () => [{ path: "C:\\Program Files\\Java\\jdk-25\\bin\\java.exe", major: 25, version: "25.0.1", vendor: "Eclipse Adoptium", arch: "amd64", managed: false }],
    available_java: () => [8, 11, 17, 21, 25],
    has_credential: () => false,
    next_port: () => 25569,
    port_status: () => null,
    software_versions: () => ["26.3.1", "26.3", "26.3-rc-1", "26.2", "26.1.2", "26.1.1", "26.1", "1.21.11", "1.21.10", "1.21.9", "1.21.8", "1.21.7", "1.21.6", "1.21.5", "1.21.4", "1.21.3", "1.21.1", "1.21", "1.20.6", "1.20.4", "1.20.1", "1.19.4", "1.18.2", "1.16.5", "1.12.2", "1.8.9"].map((id, i) => ({ id, stable: !id.includes("-"), released: new Date(Date.UTC(2026, 8 - i, 12)).toISOString() })),
    software_builds: () => [{ id: "12", label: "Build 12", stable: true }],
    required_java: () => 25,
    check_updates: () => ({ configured: false, latest: null, newer: false, url: null }),
    read_app_log: () => "",
    query_ticks: () => null,
  };
  setBackend({
    invoke: async (cmd, args) => {
      if (!answers[cmd]) throw { code: "demo", message: "This action needs the desktop app. The demo only shows the layout." };
      return answers[cmd]((args ?? {}) as Record<string, never>) as never;
    },
    listen: async (e, h) => {
      (handlers[e] ??= new Set()).add(h as (p: unknown) => void);
      return () => void handlers[e].delete(h as (p: unknown) => void);
    },
  });
}
