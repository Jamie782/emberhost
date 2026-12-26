import { useQuery } from "@tanstack/react-query";
import { Copy, FileText, Lightbulb, Play } from "lucide-react";
import { useState } from "react";
import { Button, Empty, ErrorNote, SectionTitle, Skeletons } from "@/components/ui";
import { api } from "@/services/api";
import { copyText, startServer } from "@/services/actions";
import { openServer } from "@/stores/app";
import type { CrashReport, Server } from "@/types";
import { dateTime, duration, isIdle } from "@/utils/format";

const heading = (r: CrashReport) => (r.kind === "failed_start" ? "Your server couldn't start." : r.kind === "forced" ? "Your server was ended by force." : "Your server crashed.");

function asText(r: CrashReport) {
  return [
    `${r.server_name}: ${heading(r)}`,
    `Time: ${dateTime(r.created_at)}`,
    `Server: ${r.software} ${r.version}`,
    `Java: ${r.java ?? "not started"}`,
    `Exit code: ${r.exit_code ?? "none"}`,
    ...r.findings.map((f) => `\nPossible cause: ${f.cause}\nSuggested solution: ${f.fix}`),
    "\nLast console lines:",
    ...r.tail,
  ].join("\n");
}

export default function CrashPage({ s }: { s: Server }) {
  const q = useQuery({ queryKey: ["crashes", s.id], queryFn: () => api.crashes(s.id, false) });
  const [pick, setPick] = useState<string | null>(null);
  if (q.isPending) return <Skeletons />;
  if (q.error) return <ErrorNote error={q.error} retry={() => void q.refetch()} />;
  const r = q.data.find((c) => c.id === pick) ?? q.data[0];
  if (!r) return <Empty title="No crashes recorded" body="If this server ever stops by itself, the reason shows up here." />;
  const relevant = r.findings.flatMap((f) => f.lines);
  return (
    <div>
      <div className="flex items-start justify-between gap-6">
        <div>
          <h2 className="text-[23px] font-[670]">{heading(r)}</h2>
          <p className="mt-[2px] text-fg2">
            {dateTime(r.created_at)}
            {r.uptime_secs !== null && r.kind !== "failed_start" && ` · after ${duration(r.uptime_secs)}`}
            {r.exit_code !== null && ` · exit code ${r.exit_code}`}
          </p>
        </div>
        {q.data.length > 1 && (
          <select className="input !w-[250px]" aria-label="Earlier reports" value={r.id} onChange={(e) => setPick(e.target.value)}>
            {q.data.map((c) => (
              <option key={c.id} value={c.id}>
                {dateTime(c.created_at)}
              </option>
            ))}
          </select>
        )}
      </div>

      <div className="stack mt-5">
        {(r.findings.length ? r.findings : [{ id: "unknown", cause: "EmberHost does not recognise this problem.", fix: "Read the last lines below. The first error is usually the real one. If you added a mod or plugin recently, try without it.", lines: [] }]).slice(0, 3).map((f, i) => (
          <div key={f.id} className="card flex gap-[15px] px-[21px] py-[17px]">
            <Lightbulb size={20} className={`mt-[2px] flex-none ${i ? "text-fg3" : "text-warning"}`} />
            <div>
              <div className="text-[16px] font-[620]">{f.cause}</div>
              <div className="mt-[2px] text-fg2">{f.fix}</div>
            </div>
          </div>
        ))}
      </div>

      <div className="mt-5 flex flex-wrap gap-[10px]">
        <Button variant="primary" icon={<Play size={15} />} disabled={!isIdle(s.status) || s.busy} onClick={() => void openServer(s.id, "console").then((ok) => void (ok && startServer(s.id)))}>
          Try starting again
        </Button>
        <Button onClick={() => void openServer(s.id, "settings")}>Server settings</Button>
        <Button icon={<FileText size={16} />} onClick={() => void openServer(s.id, "files", r.crash_file ?? "logs")}>
          {r.crash_file ? "Open crash file" : "Open logs"}
        </Button>
        <Button icon={<Copy size={15} />} onClick={() => void copyText(asText(r), "Crash report copied")}>
          Copy report
        </Button>
      </div>

      {relevant.length > 0 && (
        <>
          <SectionTitle>What gave it away</SectionTitle>
          <pre className="console card solo m-0 px-5 py-4 whitespace-pre-wrap text-error wrap-anywhere">{relevant.join("\n")}</pre>
        </>
      )}
      <SectionTitle>Last console lines</SectionTitle>
      <pre className="console card solo m-0 max-h-[420px] overflow-auto px-5 py-4 whitespace-pre-wrap text-fg2 wrap-anywhere">{r.tail.join("\n") || "The server wrote nothing."}</pre>
    </div>
  );
}
