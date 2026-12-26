import { useQuery, useQueryClient } from "@tanstack/react-query";
import { Ellipsis, Search, UserPlus } from "lucide-react";
import { useEffect, useState } from "react";
import { Button, Empty, ErrorNote, IconButton, Segmented, Skeletons, Tag } from "@/components/ui";
import { api } from "@/services/api";
import { attempt } from "@/services/actions";
import { ask, openMenu, type MenuItem } from "@/stores/app";
import type { Player, PlayerAction, Server } from "@/types";
import { duration, isLive } from "@/utils/format";

type View = "all" | "online" | "whitelist" | "ops" | "banned";
const VIEWS: { value: View; label: string }[] = [
  { value: "all", label: "Everyone" },
  { value: "online", label: "Online" },
  { value: "whitelist", label: "Whitelist" },
  { value: "ops", label: "Operators" },
  { value: "banned", label: "Banned" },
];
const test: Record<View, (p: Player) => boolean> = { all: () => true, online: (p) => p.online, whitelist: (p) => p.whitelisted, ops: (p) => p.op, banned: (p) => p.banned };

/** The face and hat layers of a skin, cropped with CSS. */
function Head({ p }: { p: Player }) {
  const q = useQuery({ queryKey: ["skin", p.uuid], queryFn: () => api.skin(p.uuid!), enabled: !!p.uuid, staleTime: Infinity });
  const layer = (x: number) => ({ backgroundImage: `url(${q.data})`, backgroundSize: "304px auto", backgroundPosition: `-${x}px -38px`, imageRendering: "pixelated" as const });
  return (
    <span className="relative h-[38px] w-[38px] flex-none overflow-hidden rounded-[9px] bg-button" aria-hidden>
      {q.data ? (
        <>
          <span className="absolute inset-0" style={layer(38)} />
          <span className="absolute inset-0" style={layer(190)} />
        </>
      ) : (
        <span className="grid h-full place-items-center text-[15px] font-[640] text-fg3">{p.name[0]?.toUpperCase()}</span>
      )}
    </span>
  );
}

export default function PlayersPage({ s }: { s: Server }) {
  const qc = useQueryClient();
  const q = useQuery({ queryKey: ["players", s.id], queryFn: () => api.players(s.id), refetchInterval: 10_000 });
  const [view, setView] = useState<View>("all");
  const [query, setQuery] = useState("");
  const [now, setNow] = useState(() => Date.now());
  const refresh = () => void qc.invalidateQueries({ queryKey: ["players", s.id] });
  useEffect(() => {
    void qc.invalidateQueries({ queryKey: ["players", s.id] });
  }, [s.players, s.status, s.id, qc]);
  useEffect(() => {
    const t = setInterval(() => setNow(Date.now()), 30_000);
    return () => clearInterval(t);
  }, []);

  const act = async (action: PlayerAction, name: string, value = "", done?: string) => {
    await attempt("That did not work", () => api.playerAction(s.id, action, name, value), done);
    // A running server updates its files a moment after the command.
    setTimeout(refresh, isLive(s.status) ? 600 : 0);
  };
  const withText = async (action: PlayerAction, p: Player, title: string, confirm: string, label: string, value: string, body = "", danger = false) => {
    const r = await ask({ title, body, confirm, danger, input: { label, value } });
    if (r.ok) await act(action, p.name, r.text);
  };
  const add = async () => {
    const r = await ask({ title: "Add to the whitelist", body: "They can join even while the whitelist is on.", confirm: "Add", input: { label: "Minecraft name", value: "" } });
    if (r.ok) await act("whitelist", r.text, "", `${r.text} added`);
  };

  const menu = (p: Player): MenuItem[] => {
    const off = !p.online || s.status !== "running";
    return [
      { label: "Send message…", disabled: off, onClick: () => void withText("message", p, `Message ${p.name}`, "Send", "Message", "") },
      { label: "Teleport…", disabled: off, onClick: () => void withText("teleport", p, `Teleport ${p.name}`, "Teleport", "Player name, or x y z", "") },
      ...["Survival", "Creative", "Adventure", "Spectator"].map((m) => ({ label: `Set to ${m}`, disabled: off, onClick: () => void act("gamemode", p.name, m.toLowerCase(), `${p.name} is now in ${m}`) })),
      { label: "", separator: true },
      p.whitelisted
        ? { label: "Remove from whitelist", onClick: () => void act("unwhitelist", p.name, "", `${p.name} removed`) }
        : { label: "Add to whitelist", onClick: () => void act("whitelist", p.name, "", `${p.name} added`) },
      p.op
        ? { label: "Remove operator", onClick: () => void act("deop", p.name, "", `${p.name} is no longer an operator`) }
        : {
            label: "Make operator…",
            onClick: async () => {
              const r = await ask({ title: `Make ${p.name} an operator?`, body: "Operators can use every command, including stopping the server and changing the world.", confirm: "Make operator" });
              if (r.ok) await act("op", p.name, "", `${p.name} is now an operator`);
            },
          },
      { label: "", separator: true },
      { label: "Kick…", disabled: off, danger: true, onClick: () => void withText("kick", p, `Kick ${p.name}?`, "Kick", "Reason", "Kicked by an operator", "They can join again straight away.", true) },
      p.banned
        ? { label: "Unban", onClick: () => void act("unban", p.name, "", `${p.name} can join again`) }
        : { label: "Ban…", danger: true, onClick: () => void withText("ban", p, `Ban ${p.name}?`, "Ban", "Reason", "Banned by an operator", "They are disconnected and cannot join again until you unban them.", true) },
    ];
  };

  const shown = (q.data ?? []).filter((p) => test[view](p) && p.name.toLowerCase().includes(query.toLowerCase()));
  return (
    <div>
      <div className="mb-4 flex items-center gap-3">
        <Segmented label="Show" value={view} onChange={setView} options={VIEWS} />
        <span className="flex-1" />
        <div className="relative w-[200px]">
          <Search size={15} className="absolute top-[12px] left-[13px] text-fg3" />
          <input data-search className="input !pl-[36px]" placeholder="Search" aria-label="Search players" value={query} onChange={(e) => setQuery(e.target.value)} />
        </div>
        <Button icon={<UserPlus size={16} />} onClick={() => void add()}>
          Add
        </Button>
      </div>
      {q.isPending && <Skeletons />}
      {q.error && <ErrorNote error={q.error} retry={refresh} />}
      {q.data && !shown.length && <Empty title={q.data.length ? "No one here" : "No players yet"} body={q.data.length ? undefined : "People appear here after they join for the first time."} />}
      <div className="stack">
        {shown.map((p) => (
          <div key={p.name} className="row hoverable" onContextMenu={(e) => (e.preventDefault(), openMenu(e.clientX, e.clientY, menu(p)))}>
            <Head p={p} />
            <div className="min-w-0 flex-1">
              <div className="flex items-center gap-[8px]">
                <span className="text-[16px] font-[620]">{p.name}</span>
                {p.online && <Tag color="var(--success)">Online</Tag>}
                {p.op && <Tag color="var(--warning)">Operator</Tag>}
                {p.whitelisted && <Tag>Whitelisted</Tag>}
                {p.banned && <Tag color="var(--error)">Banned</Tag>}
              </div>
              <div className="selectable truncate text-[13px] text-fg3">{p.banned && p.ban_reason ? p.ban_reason : (p.uuid ?? "Unknown id")}</div>
            </div>
            <div className="tnum text-right text-[13.5px] text-fg2">
              {p.online && p.joined_at && <div>Here for {duration((now - p.joined_at) / 1000)}</div>}
              {p.playtime_secs !== null && <div>Played {duration(p.playtime_secs)}</div>}
            </div>
            <IconButton label={`Actions for ${p.name}`} aria-haspopup="menu" onClick={(e) => openMenu(e.currentTarget.getBoundingClientRect().right - 210, e.currentTarget.getBoundingClientRect().bottom + 4, menu(p))}>
              <Ellipsis size={18} />
            </IconButton>
          </div>
        ))}
      </div>
      {!!shown.length && <p className="mt-3 text-[13px] text-fg3">Playtime comes from the active world. Ping is unavailable, because Minecraft servers do not report it outside the game.</p>}
    </div>
  );
}
