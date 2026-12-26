import { useQuery } from "@tanstack/react-query";
import { useEffect, useMemo, useState } from "react";
import { Area, AreaChart, CartesianGrid, ResponsiveContainer, Tooltip, XAxis, YAxis } from "recharts";
import { Segmented } from "@/components/ui";
import { api } from "@/services/api";
import { useApp } from "@/stores/app";
import type { Sample, Server } from "@/types";
import { bytes, duration, formatTime, isLive, memory } from "@/utils/format";

const RANGES = [
  { value: "5", label: "5 min" },
  { value: "15", label: "15 min" },
  { value: "60", label: "1 hour" },
  { value: "1440", label: "1 day" },
];

function Tile({ label, value, note }: { label: string; value: string | null; note?: string }) {
  return (
    <div className="card !h-[96px]" title={value === null ? note : undefined}>
      <span className="text-[14px] text-fg2">{label}</span>
      {value === null ? (
        <span className="text-[15px] leading-[1.3] text-fg3">
          Unavailable
          <span className="block truncate text-[12.5px]">{note}</span>
        </span>
      ) : (
        <span className="tnum truncate text-[25px] leading-[1.3] font-[680] tracking-[-0.025em]">{value}</span>
      )}
    </div>
  );
}

export function Dashboard({ s }: { s: Server }) {
  const now = useApp((st) => st.metrics.servers[s.id]);
  const [range, setRange] = useState("5");
  const [tick, setTick] = useState(() => Date.now());
  const running = s.status === "running";
  const live = isLive(s.status);
  const disk = useQuery({ queryKey: ["disk", s.id], queryFn: () => api.diskUsage(s.id), refetchInterval: 60_000 });
  const net = useQuery({ queryKey: ["network", s.id], queryFn: () => api.network(s.id) });
  const history = useQuery({ queryKey: ["history", s.id, range], queryFn: () => api.history(s.id, Number(range)), refetchInterval: range === "1440" ? 60_000 : 10_000, staleTime: 0 });

  useEffect(() => {
    if (!live) return;
    const t = setInterval(() => setTick(Date.now()), 1000);
    return () => clearInterval(t);
  }, [live]);

  // Timings come from a console question, so ask only while someone is looking.
  useEffect(() => {
    if (!running) return;
    const ask = () => !document.hidden && void api.queryTicks(s.id).catch(() => {});
    ask();
    const t = setInterval(ask, 15_000);
    return () => clearInterval(t);
  }, [running, s.id]);

  const data = useMemo(() => {
    const h = history.data ?? [];
    return now && now.time > (h.at(-1)?.time ?? 0) ? [...h, now] : h;
  }, [history.data, now]);

  const off = "The server is not running";
  const tickNote = !running ? off : s.software === "velocity" ? "Proxies do not run a world" : "This version does not report it";
  return (
    <div className="flex flex-col gap-[18px]">
      <section className="stats" aria-label="Live usage">
        <Tile label="CPU" value={now ? `${now.cpu.toFixed(now.cpu < 10 ? 1 : 0)}%` : null} note={live ? "Measuring…" : off} />
        <Tile label="Memory" value={now ? bytes(now.memory) : null} note={live ? "Measuring…" : off} />
        <Tile label="Players online" value={running && s.software !== "velocity" ? `${s.players}${s.max_players ? ` / ${s.max_players}` : ""}` : null} note={running ? "Not reported by proxies" : off} />
        <Tile label="Uptime" value={live && s.started_at ? duration((tick - s.started_at) / 1000) : null} note={off} />
      </section>
      <section className="stats" aria-label="Details">
        <Tile label="Ticks per second" value={now?.tps != null ? now.tps.toFixed(1) : null} note={tickNote} />
        <Tile label="Milliseconds per tick" value={now?.mspt != null ? now.mspt.toFixed(1) : null} note={tickNote} />
        <Tile label="Disk used" value={disk.data !== undefined ? bytes(disk.data) : null} note="Measuring…" />
        <Tile label="Address on this network" value={net.data?.lan ?? null} note={net.isPending ? "Looking…" : "No network connection"} />
      </section>

      <div className="mt-2 flex items-center justify-between">
        <h2 className="text-[17px] font-[640]">History</h2>
        <Segmented label="Time range" value={range} onChange={setRange} options={RANGES} />
      </div>
      <div className="grid grid-cols-2 gap-[6px]">
        <Chart title="CPU" data={data} field="cpu" color="var(--info)" max={100} ticks={[0, 25, 50, 75, 100]} format={(v) => `${v.toFixed(0)}%`} radius="28px 6px 6px 28px" />
        <Chart title="Memory" data={data} field="memory" color="var(--accent)" max={s.max_ram_mb * 1048576 * 1.15} ticks={[0, 0.5, 1].map((f) => f * s.max_ram_mb * 1048576)} format={(v) => memory(v / 1048576)} radius="6px 28px 28px 6px" />
      </div>
      <p className="text-[13px] text-fg3">CPU is the share of this whole computer. Memory is what the process really uses, which can be a little above its {memory(s.max_ram_mb)} limit because Java needs some for itself.</p>
    </div>
  );
}

function Chart({ title, data, field, color, max, ticks, format, radius }: { title: string; data: Sample[]; field: "cpu" | "memory"; color: string; max: number; ticks: number[]; format: (v: number) => string; radius: string }) {
  return (
    <figure className="card m-0 px-[20px] pt-[16px] pb-[10px]" style={{ borderRadius: radius }}>
      <figcaption className="mb-2 flex justify-between text-[14px] text-fg2">
        {title}
        <span className="tnum font-[600] text-fg">{data.length ? format(data.at(-1)![field]) : ""}</span>
      </figcaption>
      <div className="h-[178px]">
        {data.length > 1 ? (
          <ResponsiveContainer>
            <AreaChart data={data} margin={{ top: 4, right: 0, bottom: 0, left: 0 }}>
              <CartesianGrid vertical={false} stroke="var(--border-soft)" />
              <XAxis dataKey="time" type="number" scale="time" domain={["dataMin", "dataMax"]} tickFormatter={formatTime} tick={{ fill: "var(--text-3)", fontSize: 12 }} tickLine={false} axisLine={false} minTickGap={70} />
              <YAxis domain={[0, max]} width={64} orientation="right" ticks={ticks} tickFormatter={format} tick={{ fill: "var(--text-3)", fontSize: 12 }} tickLine={false} axisLine={false} />
              <Tooltip
                cursor={{ stroke: "var(--text-3)", strokeWidth: 1 }}
                content={({ active, payload }) => {
                  const p = payload?.[0]?.payload as Sample | undefined;
                  return active && p ? (
                    <div className="tnum rounded-[12px] border border-line bg-elevated px-3 py-2 text-[13px]">
                      <div className="font-[620]">{format(p[field])}</div>
                      <div className="text-fg2">{new Date(p.time).toLocaleTimeString()}</div>
                    </div>
                  ) : null;
                }}
              />
              <Area dataKey={field} type="monotone" stroke={color} strokeWidth={2} fill={color} fillOpacity={0.1} isAnimationActive={false} activeDot={{ r: 4, stroke: "var(--card)", strokeWidth: 2 }} />
            </AreaChart>
          </ResponsiveContainer>
        ) : (
          <p className="grid h-full place-items-center text-[14px] text-fg3">No data for this period. It is recorded while the server runs.</p>
        )}
      </div>
    </figure>
  );
}
