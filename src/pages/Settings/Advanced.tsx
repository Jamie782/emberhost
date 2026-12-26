import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { Button, ErrorNote, Field, Row, SectionTitle, Switch, Tag } from "@/components/ui";
import { api } from "@/services/api";
import { attempt, copyText, savePrefs } from "@/services/actions";
import { native } from "@/services/native";
import { ask, useApp } from "@/stores/app";
import type { Preferences } from "@/types";
import { diagnostics } from "@/utils/diagnostics";
import type { SectionProps } from "./Sections";

function Program({ title, hint, value, onChange }: { title: string; hint: string; value: string | null; onChange: (v: string | null) => void }) {
  return (
    <Row title={title} hint={<span className="wrap-anywhere">{value ?? hint}</span>}>
      {value && (
        <Button small variant="ghost" onClick={() => onChange(null)}>
          Reset
        </Button>
      )}
      <Button
        small
        onClick={async () => {
          const f = await native.pickFile(`Find ${title}`);
          if (f) onChange(f);
        }}
      >
        Choose
      </Button>
    </Row>
  );
}

function CurseForgeKey() {
  const has = useQuery({ queryKey: ["credential", "curseforge"], queryFn: () => api.hasCredential("curseforge") });
  const [key, setKey] = useState("");
  const save = async (v: string) => {
    await attempt("The key was not saved", () => api.setCredential("curseforge", v), v ? "Key saved" : "Key removed");
    setKey("");
    void has.refetch();
  };
  return (
    <form className="card solo flex items-end gap-[10px] p-[22px]" onSubmit={(e) => (e.preventDefault(), void save(key.trim()))}>
      <Field label="CurseForge API key" className="flex-1" hint="Get one at console.curseforge.com. It is kept in your system's credential store, not in EmberHost's files.">
        <input className="input" type="password" autoComplete="off" placeholder={has.data ? "Saved" : ""} value={key} onChange={(e) => setKey(e.target.value)} />
      </Field>
      <div className="mb-[27px] flex gap-2">
        {has.data && (
          <Button small variant="ghost" onClick={() => void save("")}>
            Remove
          </Button>
        )}
        <Button small type="submit" className="!h-[40px]" disabled={!key.trim()}>
          Save
        </Button>
      </div>
    </form>
  );
}

export function Advanced({ p, info }: SectionProps) {
  const [showLog, setShowLog] = useState(false);
  const log = useQuery({ queryKey: ["app-log"], queryFn: api.appLog, enabled: showLog, staleTime: 0 });
  const replaceAll = async (next: Preferences, done: string) => {
    await attempt("The settings were not changed", async () => useApp.setState({ prefs: await api.setPreferences(next), info: await api.info() }), done);
  };
  return (
    <>
      <SectionTitle>Other programs</SectionTitle>
      <div className="stack">
        <Program title="Minecraft Launcher" hint="Found automatically when installed in the usual place." value={p.launcher_path} onChange={(launcher_path) => void savePrefs({ launcher_path })} />
        <Program title="Prism Launcher" hint="Found automatically when installed in the usual place." value={p.prism_path} onChange={(prism_path) => void savePrefs({ prism_path })} />
        <Program title="ngrok" hint="Needed only for ngrok tunnels." value={p.ngrok_path} onChange={(ngrok_path) => void savePrefs({ ngrok_path })} />
      </div>
      <div className="mt-[6px]">
        <CurseForgeKey />
      </div>

      <SectionTitle>Your settings</SectionTitle>
      <div className="stack">
        <Row title="Export settings" hint="Saves these settings, without your servers or keys.">
          <Button
            small
            onClick={async () => {
              const f = await native.saveFile("Export settings", "emberhost-settings.json");
              if (f) await attempt("The settings were not exported", () => api.exportPreferences(f), "Settings exported");
            }}
          >
            Export
          </Button>
        </Row>
        <Row title="Import settings" hint="Replaces the settings you have now.">
          <Button
            small
            onClick={async () => {
              const f = await native.pickFile("Import settings", ["json"]);
              const next = f && (await attempt("That file could not be read", () => api.readPreferences(f)));
              if (!next) return;
              const r = await ask({ title: "Replace your settings?", body: "Your servers and backups are not affected.", confirm: "Replace" });
              if (r.ok) await replaceAll(next, "Settings imported");
            }}
          >
            Import
          </Button>
        </Row>
        <Row title="Reset all settings" hint="Your servers and backups are not affected.">
          <Button
            small
            variant="danger"
            onClick={async () => {
              const r = await ask({ title: "Reset all settings?", body: "Everything on these pages goes back to how it was when you installed EmberHost.", confirm: "Reset", danger: true });
              if (r.ok) await attempt("The settings were not reset", async () => useApp.setState({ prefs: await api.resetPreferences(), info: await api.info() }), "Settings reset");
            }}
          >
            Reset
          </Button>
        </Row>
      </div>

      <SectionTitle>Diagnostics</SectionTitle>
      <div className="stack">
        <Row title="Developer mode" hint="Writes more detail to EmberHost's own log.">
          <Switch label="Developer mode" checked={p.developer_mode} onChange={(developer_mode) => void savePrefs({ developer_mode })} />
        </Row>
        <Row title="This computer" hint={`${info.system.os}, ${info.system.arch}, ${info.system.cpus} processors`}>
          {info.debug && <Tag>Development build</Tag>}
          <Button small onClick={() => void copyText(diagnostics(info), "Details copied")}>
            Copy details
          </Button>
        </Row>
        <Row title="EmberHost's data" hint={<span className="selectable wrap-anywhere">{info.data_dir}</span>}>
          <Button small onClick={() => void attempt("The folder could not be opened", api.openDataDir)}>
            Open folder
          </Button>
        </Row>
        <Row title="EmberHost's log">
          <Button small onClick={() => setShowLog(!showLog)}>
            {showLog ? "Hide" : "Show"}
          </Button>
        </Row>
      </div>
      {showLog && (
        <div className="mt-[6px]">
          {log.error ? <ErrorNote error={log.error} /> : <pre className="console card solo m-0 max-h-[360px] overflow-auto px-5 py-4 whitespace-pre-wrap text-fg2 wrap-anywhere">{log.data || "The log is empty."}</pre>}
        </div>
      )}
    </>
  );
}
