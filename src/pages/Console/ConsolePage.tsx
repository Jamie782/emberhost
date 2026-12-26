import { useVirtualizer } from "@tanstack/react-virtual";
import { ArrowDown, ChevronRight, Download, Eraser, Maximize2, Minimize2, Pause, Play, Search } from "lucide-react";
import { memo, useEffect, useMemo, useRef, useState } from "react";
import { Button, IconButton } from "@/components/ui";
import { api } from "@/services/api";
import { attempt } from "@/services/actions";
import { on } from "@/services/backend";
import { native } from "@/services/native";
import type { ConsoleLine, Server } from "@/types";
import { levelOf, parseAnsi, stripAnsi, type Level } from "@/utils/ansi";
import { mergeLines } from "@/utils/console";

type Row = ConsoleLine & { plain: string; level: Level };
const cache = new WeakMap<ConsoleLine, Row>();
const toRow = (l: ConsoleLine): Row => {
  let r = cache.get(l);
  if (!r) {
    const plain = stripAnsi(l.text);
    cache.set(l, (r = { ...l, plain, level: l.stream === "stdout" || l.stream === "stderr" ? levelOf(plain, l.stream) : "info" }));
  }
  return r;
};

/** Command history and cleared position outlive the tab, per server. */
const history = new Map<string, string[]>();
const cleared = new Map<string, number>();

const clock = (t: number) => new Date(t).toLocaleTimeString(undefined, { hour12: false });

const Line = memo(function Line({ row, hit }: { row: Row; hit: boolean }) {
  const cls = row.stream === "input" ? "command" : row.stream === "system" ? "system" : row.level;
  return (
    <div className={`console-line ${cls} ${hit ? "hit" : ""}`}>
      <time>{clock(row.time)}</time>
      <span className="min-w-0 flex-1">
        {row.stream === "input" && "› "}
        {parseAnsi(row.text).map((s, i) => (
          <span key={i} style={{ color: s.color, fontWeight: s.bold ? 700 : undefined, fontStyle: s.italic ? "italic" : undefined, textDecoration: s.underline ? "underline" : undefined }}>
            {s.text}
          </span>
        ))}
        {!row.text && "\u00a0"}
      </span>
    </div>
  );
});

export default function ConsolePage({ s }: { s: Server }) {
  const [lines, setLines] = useState<ConsoleLine[]>([]);
  const [from, setFrom] = useState(cleared.get(s.id) ?? 0);
  const [filter, setFilter] = useState<"all" | "warn" | "error">("all");
  const [query, setQuery] = useState("");
  const [follow, setFollow] = useState(true);
  const [full, setFull] = useState(false);
  const box = useRef<HTMLDivElement>(null);

  useEffect(() => {
    let alive = true;
    let early: ConsoleLine[] | null = [];
    // Subscribe before taking the snapshot, then merge, so no line is lost.
    const sub = on<{ id: string; lines: ConsoleLine[] }>("console", (e) => {
      if (e.id !== s.id || !alive) return;
      if (early) early = early.concat(e.lines);
      else setLines((l) => mergeLines(l, e.lines));
    });
    void sub.then(async () => {
      const snap = await attempt("The console could not be read", () => api.console(s.id));
      if (!alive) return;
      setLines(mergeLines(snap ?? [], early ?? []));
      early = null;
    });
    return () => {
      alive = false;
      void sub.then((off) => off());
    };
  }, [s.id]);

  const rows = useMemo(
    () => lines.filter((l) => l.seq >= from).map(toRow).filter((r) => filter === "all" || r.level === "error" || (filter === "warn" && r.level === "warn")),
    [lines, from, filter],
  );
  const needle = query.trim().toLowerCase();
  const hits = useMemo(() => (needle ? rows.flatMap((r, i) => (r.plain.toLowerCase().includes(needle) ? [i] : [])) : []), [rows, needle]);
  const [hit, setHit] = useState(0);

  const v = useVirtualizer({ count: rows.length, getScrollElement: () => box.current, estimateSize: () => 20, overscan: 30, getItemKey: (i) => rows[i].seq });
  const count = rows.length;
  useEffect(() => {
    if (follow && count) v.scrollToIndex(count - 1, { align: "end" });
  }, [count, follow, v, full]);
  const jump = (n: number) => {
    if (!hits.length) return;
    const i = (n + hits.length) % hits.length;
    setHit(i);
    setFollow(false);
    v.scrollToIndex(hits[i], { align: "center" });
  };

  const save = async () => {
    const p = await native.saveFile("Export console", `${s.name}-console.log`);
    if (p) await attempt("The console was not exported", () => api.exportConsole(s.id, p), "Console exported");
  };

  return (
    <div className={full ? "fixed inset-0 z-30 flex flex-col bg-[var(--bg)] p-4" : "flex min-h-0 flex-1 flex-col"}>
      <div className="mb-[10px] flex flex-none items-center gap-[8px]">
        <div className="relative w-[250px]">
          <Search size={15} className="absolute top-[12px] left-[13px] text-fg3" />
          <input
            data-search
            className="input !pl-[36px]"
            placeholder="Search"
            aria-label="Search the console"
            value={query}
            onChange={(e) => (setQuery(e.target.value), setHit(-1))}
            onKeyDown={(e) => e.key === "Enter" && jump(hit + (e.shiftKey ? -1 : 1))}
          />
        </div>
        {needle && (
          <span className="tnum text-[13.5px] text-fg2" aria-live="polite">
            {hits.length ? `${Math.max(0, hit) + 1} of ${hits.length}` : "No matches"}
          </span>
        )}
        <select className="input !w-[190px]" aria-label="Show" value={filter} onChange={(e) => setFilter(e.target.value as typeof filter)}>
          <option value="all">Everything</option>
          <option value="warn">Warnings and errors</option>
          <option value="error">Errors only</option>
        </select>
        <span className="flex-1" />
        <IconButton label={follow ? "Pause scrolling" : "Follow new lines"} onClick={() => setFollow(!follow)}>
          {follow ? <Pause size={17} /> : <Play size={17} />}
        </IconButton>
        <IconButton
          label="Clear view"
          onClick={() => {
            const next = (lines.at(-1)?.seq ?? -1) + 1;
            cleared.set(s.id, next);
            setFrom(next);
          }}
        >
          <Eraser size={17} />
        </IconButton>
        <IconButton label="Export log" onClick={() => void save()}>
          <Download size={17} />
        </IconButton>
        <IconButton label={full ? "Leave full view" : "Full view"} onClick={() => setFull(!full)}>
          {full ? <Minimize2 size={17} /> : <Maximize2 size={17} />}
        </IconButton>
      </div>

      <div className="card relative flex min-h-0 flex-1 flex-col overflow-hidden rounded-[24px]">
        <div
          ref={box}
          className="console min-h-0 flex-1 overflow-y-auto py-[14px]"
          role="log"
          aria-label="Console output"
          tabIndex={0}
          onWheel={(e) => e.deltaY < 0 && setFollow(false)}
          onScroll={(e) => {
            const b = e.currentTarget;
            if (!follow && b.scrollHeight - b.scrollTop - b.clientHeight < 4 && !needle) setFollow(true);
          }}
        >
          {rows.length ? (
            <div style={{ height: v.getTotalSize(), position: "relative" }}>
              {v.getVirtualItems().map((i) => (
                <div key={i.key} data-index={i.index} ref={v.measureElement} style={{ position: "absolute", top: 0, left: 0, width: "100%", transform: `translateY(${i.start}px)` }}>
                  <Line row={rows[i.index]} hit={!!needle && rows[i.index].plain.toLowerCase().includes(needle)} />
                </div>
              ))}
            </div>
          ) : (
            <p className="px-5 font-sans text-[14.5px] text-fg3">{lines.length ? "Nothing to show with this filter." : "The console fills up when the server starts."}</p>
          )}
        </div>
        {!follow && (
          <Button small className="absolute right-5 bottom-[70px]" icon={<ArrowDown size={14} />} onClick={() => setFollow(true)}>
            Jump to bottom
          </Button>
        )}
        <CommandLine s={s} />
      </div>
    </div>
  );
}

function CommandLine({ s }: { s: Server }) {
  const [text, setText] = useState("");
  const [at, setAt] = useState<number | null>(null);
  const on = s.status === "running" || s.status === "starting";
  const past = history.get(s.id) ?? [];
  const recall = (i: number | null) => {
    setAt(i);
    setText(i === null ? "" : past[i]);
  };
  return (
    <form
      className="flex h-[54px] flex-none items-center gap-[10px] border-t border-soft pr-[10px] pl-[18px]"
      onSubmit={async (e) => {
        e.preventDefault();
        const c = text.trim();
        if (!c) return;
        if ((await attempt("The command was not sent", async () => (await api.send(s.id, c), true))) === undefined) return;
        history.set(s.id, [...past.filter((p) => p !== c), c].slice(-100));
        setText("");
        setAt(null);
      }}
    >
      <ChevronRight size={17} className="flex-none text-fg3" />
      <input
        className="bare h-full min-w-0 flex-1 bg-transparent font-mono text-[13.5px] outline-none select-text"
        spellCheck={false}
        autoComplete="off"
        disabled={!on}
        aria-label="Console command"
        placeholder={on ? "Type a command, for example: say Hello" : "Start the server to send commands"}
        value={text}
        onChange={(e) => (setText(e.target.value), setAt(null))}
        onKeyDown={(e) => {
          if (e.key === "ArrowUp" && past.length) recall(at === null ? past.length - 1 : Math.max(0, at - 1));
          else if (e.key === "ArrowDown" && at !== null) recall(at + 1 < past.length ? at + 1 : null);
          else return;
          e.preventDefault();
        }}
      />
      <Button small type="submit" disabled={!on || !text.trim()}>
        Send
      </Button>
    </form>
  );
}
