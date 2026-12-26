import { Copy, ExternalLink } from "lucide-react";
import { useState } from "react";
import { Button, SectionTitle, Switch } from "@/components/ui";
import { api } from "@/services/api";
import { attempt, copyText } from "@/services/actions";
import { native } from "@/services/native";
import { useApp } from "@/stores/app";
import { diagnostics } from "@/utils/diagnostics";
import { GUIDES } from "./guides";

/** Set when building, for a build that has a public issue tracker. */
const ISSUES = import.meta.env.VITE_ISSUES_URL as string | undefined;

export default function HelpPage({ topic }: { topic?: string }) {
  return (
    <div className="page" key={topic}>
      {topic === "report" ? <Report /> : <Guides />}
    </div>
  );
}

function Guides() {
  return (
    <div className="max-w-[760px]">
      <h1 className="page-title">Help &amp; tutorials</h1>
      <p className="page-sub mb-[24px]">Short guides for the things people ask most.</p>
      <div className="stack">
        {GUIDES.map((g) => (
          <details key={g.title} className="card px-[22px] py-[17px]">
            <summary className="text-[16px] font-[620]">{g.title}</summary>
            <ol className="mt-3 list-decimal space-y-[6px] pl-5 text-fg2">
              {g.steps.map((s) => (
                <li key={s}>{s}</li>
              ))}
            </ol>
          </details>
        ))}
      </div>
    </div>
  );
}

function Report() {
  const info = useApp((s) => s.info);
  const [text, setText] = useState("");
  const [log, setLog] = useState<string | null>(null);
  const report = [`What happened:\n${text.trim() || "(describe it here)"}`, info ? diagnostics(info) : "", log !== null ? `EmberHost log:\n${log}` : ""].filter(Boolean).join("\n\n");
  return (
    <div className="max-w-[760px]">
      <h1 className="page-title">Report an issue</h1>
      <p className="page-sub mb-[24px]">EmberHost sends nothing by itself. You see the whole report before you share it.</p>
      <label className="flex flex-col gap-2">
        <span className="font-[550]">What happened, and what did you expect?</span>
        <textarea className="input !h-[130px] !py-3" value={text} onChange={(e) => setText(e.target.value)} />
      </label>
      <div className="stack mt-4">
        <div className="row">
          <div className="flex-1">
            <div className="font-[550]">Include EmberHost's log</div>
            <div className="text-[13.5px] text-fg2">It can contain folder names, so read it before sharing.</div>
          </div>
          <Switch
            label="Include EmberHost's log"
            checked={log !== null}
            onChange={async (on) => setLog(on ? ((await attempt("The log could not be read", api.appLog))?.split("\n").slice(-80).join("\n") ?? null) : null)}
          />
        </div>
      </div>
      <SectionTitle>Your report</SectionTitle>
      <pre className="console card solo m-0 max-h-[300px] overflow-auto px-5 py-4 whitespace-pre-wrap text-fg2 wrap-anywhere">{report}</pre>
      <div className="mt-4 flex gap-[10px]">
        <Button variant="primary" icon={<Copy size={15} />} onClick={() => void copyText(report, "Report copied")}>
          Copy report
        </Button>
        {ISSUES && (
          <Button icon={<ExternalLink size={15} />} onClick={() => void native.openExternal(ISSUES)}>
            Open issue tracker
          </Button>
        )}
      </div>
      {!ISSUES && <p className="mt-3 text-[13.5px] text-fg3">This build has no public issue tracker. Send the report to whoever gave you EmberHost.</p>}
    </div>
  );
}
