import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect, useState } from "react";
import { JavaSelect, useJava } from "@/components/server/JavaSelect";
import { Button, Empty, ErrorNote, Field, Progress, SectionTitle, Skeletons, Tag } from "@/components/ui";
import { api } from "@/services/api";
import { attempt, savePrefs } from "@/services/actions";
import { on } from "@/services/backend";
import { native } from "@/services/native";
import { bytes } from "@/utils/format";
import type { SectionProps } from "./Sections";

export function Java({ p }: SectionProps) {
  const qc = useQueryClient();
  const java = useJava();
  const offered = useQuery({ queryKey: ["java-available"], queryFn: api.availableJava, staleTime: Infinity });
  const [major, setMajor] = useState("");
  const [progress, setProgress] = useState<{ major: number; done: number; total: number | null } | null>(null);
  const [args, setArgs] = useState(p.default_jvm_args);
  useEffect(() => {
    const sub = on<{ major: number; done: number; total: number | null }>("java-progress", setProgress);
    return () => void sub.then((off) => off());
  }, []);
  const newest = offered.data?.length ? Math.max(...offered.data) : undefined;
  const refresh = () => void qc.invalidateQueries({ queryKey: ["java"] });
  const install = async (m: number) => {
    setProgress({ major: m, done: 0, total: null });
    await attempt(`Java ${m} was not installed`, () => api.installJava(m), `Java ${m} installed`);
    setProgress(null);
    refresh();
  };
  const add = async () => {
    const f = await native.pickFile("Find the java program");
    if (!f) return;
    await attempt("That is not a usable Java", () => api.addJava(f), "Java added");
    refresh();
  };
  return (
    <>
      <p className="mb-4 text-fg2">You rarely need this page. EmberHost picks the right Java for each server and downloads it when it is missing.</p>
      {java.isPending && <Skeletons rows={2} />}
      {java.error && <ErrorNote error={java.error} retry={refresh} />}
      {java.data?.length === 0 && <Empty title="No Java found" body="It is downloaded for you when a server needs it." />}
      <div className="stack">
        {java.data?.map((j) => (
          <div key={j.path} className="row">
            <div className="min-w-0 flex-1">
              <div className="flex items-center gap-[9px] font-[600]">
                Java {j.major}
                <span className="font-[450] text-fg2">
                  {j.version}, {j.vendor}, {j.arch}
                </span>
                {j.managed && <Tag>EmberHost</Tag>}
              </div>
              <div className="selectable truncate text-[13px] text-fg3" title={j.path}>
                {j.path}
              </div>
            </div>
          </div>
        ))}
      </div>
      <SectionTitle
        action={
          <Button small onClick={() => void add()}>
            Add from this computer
          </Button>
        }
      >
        Get another version
      </SectionTitle>
      {offered.error ? (
        <ErrorNote error={offered.error} retry={() => void offered.refetch()} />
      ) : (
        <div className="card solo flex items-center gap-3 px-[21px] py-[14px]">
          <p className="flex-1 text-[14px] text-fg2">Free builds from Eclipse Temurin, checked after download.</p>
          <select className="input !w-[130px]" aria-label="Java version" disabled={!offered.data || !!progress} value={major || (newest ?? "")} onChange={(e) => setMajor(e.target.value)}>
            {offered.data?.map((m) => (
              <option key={m} value={m}>
                Java {m}
              </option>
            ))}
          </select>
          <Button small disabled={!offered.data?.length || !!progress} onClick={() => void install(Number(major || newest))}>
            Download
          </Button>
        </div>
      )}
      {progress && (
        <div className="card solo mt-[6px] px-[21px] py-4">
          <div className="mb-2 flex justify-between">
            <span>Downloading Java {progress.major}</span>
            <span className="tnum text-fg2">{progress.total ? `${bytes(progress.done)} of ${bytes(progress.total)}` : ""}</span>
          </div>
          <Progress label="Java download" value={progress.total ? progress.done / progress.total : null} />
        </div>
      )}
      <SectionTitle>Defaults for new servers</SectionTitle>
      <div className="card solo flex flex-col gap-4 p-[22px]">
        <Field label="Java">
          <JavaSelect value={p.default_java ?? ""} onChange={(v) => void savePrefs({ default_java: v || null })} />
        </Field>
        <Field label="Extra JVM arguments">
          <input className="input !font-mono !text-[13px]" spellCheck={false} value={args} onChange={(e) => setArgs(e.target.value)} onBlur={() => args !== p.default_jvm_args && void savePrefs({ default_jvm_args: args })} />
        </Field>
      </div>
    </>
  );
}
